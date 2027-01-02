use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_WINDOW_CAPACITY: usize = 32;
const DEFAULT_WINDOW_DURATION_US: u64 = 1_000_000;
const DEFAULT_HIGH_LOAD_PERMILLE: u16 = 850;
const DEFAULT_CRITICAL_LOAD_PERMILLE: u16 = 950;
const DEFAULT_RECOVERY_LOAD_PERMILLE: u16 = 650;
const DEFAULT_TRIP_CONSECUTIVE_XRUNS: u32 = 3;
const DEFAULT_TRIP_WINDOW_XRUNS: u32 = 5;
const DEFAULT_TRIP_SUSTAINED_HIGH_SAMPLES: usize = 6;
const DEFAULT_INITIAL_COOLDOWN_US: u64 = 500_000;
const DEFAULT_MAX_COOLDOWN_US: u64 = 16_000_000;
const DEFAULT_BACKOFF_NUM: u32 = 2;
const DEFAULT_BACKOFF_DEN: u32 = 1;
const DEFAULT_HALF_OPEN_PROBE_SAMPLES: u32 = 4;
const DEFAULT_STABLE_RESET_SAMPLES: u32 = 16;
const DEFAULT_MAX_TRANSITION_HISTORY: usize = 64;
const DEFAULT_ATTRIBUTION_TOP_N: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakerState {
    Closed,
    HalfOpen,
    Open,
}

impl BreakerState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "闭合正常",
            Self::HalfOpen => "半开探测",
            Self::Open => "熔断开启",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShedStage {
    None,
    Stage1BypassNonCriticalEffects,
    Stage2MuteNonSoloTracks,
    Stage3GlobalProtectiveMute,
}

impl ShedStage {
    pub fn escalate(self) -> Self {
        match self {
            Self::None => Self::Stage1BypassNonCriticalEffects,
            Self::Stage1BypassNonCriticalEffects => Self::Stage2MuteNonSoloTracks,
            Self::Stage2MuteNonSoloTracks => Self::Stage3GlobalProtectiveMute,
            Self::Stage3GlobalProtectiveMute => Self::Stage3GlobalProtectiveMute,
        }
    }

    pub fn step_down(self) -> Self {
        match self {
            Self::None => Self::None,
            Self::Stage1BypassNonCriticalEffects => Self::None,
            Self::Stage2MuteNonSoloTracks => Self::Stage1BypassNonCriticalEffects,
            Self::Stage3GlobalProtectiveMute => Self::Stage2MuteNonSoloTracks,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无降载",
            Self::Stage1BypassNonCriticalEffects => "一级降载：旁路非关键效果器与混响",
            Self::Stage2MuteNonSoloTracks => "二级降载：静默非独奏轨道",
            Self::Stage3GlobalProtectiveMute => "三级降载：全局保护静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectRole {
    CriticalDynamics,
    CoreInstrument,
    NonCriticalReverb,
    NonCriticalDelay,
    NonCriticalModulation,
    MeteringAnalysis,
}

impl EffectRole {
    pub fn is_non_critical(self) -> bool {
        matches!(
            self,
            Self::NonCriticalReverb
                | Self::NonCriticalDelay
                | Self::NonCriticalModulation
                | Self::MeteringAnalysis
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CriticalDynamics => "关键动态保护",
            Self::CoreInstrument => "核心乐器音源",
            Self::NonCriticalReverb => "非关键混响效果",
            Self::NonCriticalDelay => "非关键延迟效果",
            Self::NonCriticalModulation => "非关键调制效果",
            Self::MeteringAnalysis => "辅助计量分析",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackPriority {
    MasterBus,
    SoloTrack,
    CriticalBus,
    StandardTrack,
    AuxiliarySend,
}

impl TrackPriority {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasterBus => "主输出总线",
            Self::SoloTrack => "独奏优先轨",
            Self::CriticalBus => "关键编组总线",
            Self::StandardTrack => "普通音频轨",
            Self::AuxiliarySend => "辅助发送轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AttributionKind {
    Track,
    Effect,
}

impl AttributionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::Effect => "效果器",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TripReason {
    ConsecutiveXRuns {
        count: u32,
        threshold: u32,
    },
    WindowXRunBurst {
        total: u32,
        threshold: u32,
    },
    SustainedDspOverload {
        high_samples: usize,
        avg_load_permille: u16,
        threshold_permille: u16,
    },
    CriticalDspSpike {
        peak_load_permille: u16,
        threshold_permille: u16,
    },
    HalfOpenProbeFailed {
        load_permille: u16,
        xruns: u32,
    },
}

impl TripReason {
    pub fn describe_zh(&self) -> String {
        match self {
            Self::ConsecutiveXRuns { count, threshold } => {
                format!("连续 XRun 回调次数达到 {count} 次，超过阈值 {threshold} 次")
            }
            Self::WindowXRunBurst { total, threshold } => {
                format!("滑动时间窗内累计 XRun 达到 {total} 次，超过阈值 {threshold} 次")
            }
            Self::SustainedDspOverload {
                high_samples,
                avg_load_permille,
                threshold_permille,
            } => {
                format!(
                    "滑动窗口内持续高负载样本达 {high_samples} 次，平均负载 {}‰，超过阈值 {}‰",
                    avg_load_permille, threshold_permille
                )
            }
            Self::CriticalDspSpike {
                peak_load_permille,
                threshold_permille,
            } => {
                format!(
                    "检测到临界 DSP 负载尖峰 {}‰，超过临界阈值 {}‰",
                    peak_load_permille, threshold_permille
                )
            }
            Self::HalfOpenProbeFailed {
                load_permille,
                xruns,
            } => {
                format!(
                    "半开探测阶段失稳：回调负载 {}‰，XRun 次数 {xruns}，重新触发熔断",
                    load_permille
                )
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitBreakerError {
    InvalidConfig(String),
    InvalidSample(String),
    NonMonotonicTimestamp { previous_us: u64, current_us: u64 },
    NonMonotonicSequence { previous: u64, current: u64 },
    DuplicateTrackId(String),
    DuplicateEffectId(String),
    UnknownTrackForEffect { effect_id: String, track_id: String },
}

impl fmt::Display for CircuitBreakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "断路器配置无效：{msg}"),
            Self::InvalidSample(msg) => write!(f, "音频回调采样无效：{msg}"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => write!(
                f,
                "回调时间戳未单调递增：上一次为 {previous_us} 微秒，当前为 {current_us} 微秒"
            ),
            Self::NonMonotonicSequence { previous, current } => write!(
                f,
                "回调序号未严格递增：上一次为 {previous}，当前为 {current}"
            ),
            Self::DuplicateTrackId(track_id) => write!(f, "轨道标识重复：{track_id}"),
            Self::DuplicateEffectId(effect_id) => write!(f, "效果器标识重复：{effect_id}"),
            Self::UnknownTrackForEffect {
                effect_id,
                track_id,
            } => write!(f, "效果器 {effect_id} 绑定的所属轨道 {track_id} 未注册"),
        }
    }
}

impl Error for CircuitBreakerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlidingWindowConfig {
    pub window_capacity: usize,
    pub window_duration_us: u64,
    pub high_load_ratio_permille: u16,
    pub critical_load_ratio_permille: u16,
    pub recovery_load_ratio_permille: u16,
    pub trip_consecutive_xruns: u32,
    pub trip_window_xrun_count: u32,
    pub trip_sustained_high_load_samples: usize,
}

impl Default for SlidingWindowConfig {
    fn default() -> Self {
        Self {
            window_capacity: DEFAULT_WINDOW_CAPACITY,
            window_duration_us: DEFAULT_WINDOW_DURATION_US,
            high_load_ratio_permille: DEFAULT_HIGH_LOAD_PERMILLE,
            critical_load_ratio_permille: DEFAULT_CRITICAL_LOAD_PERMILLE,
            recovery_load_ratio_permille: DEFAULT_RECOVERY_LOAD_PERMILLE,
            trip_consecutive_xruns: DEFAULT_TRIP_CONSECUTIVE_XRUNS,
            trip_window_xrun_count: DEFAULT_TRIP_WINDOW_XRUNS,
            trip_sustained_high_load_samples: DEFAULT_TRIP_SUSTAINED_HIGH_SAMPLES,
        }
    }
}

impl SlidingWindowConfig {
    pub fn validate(&self) -> Result<(), CircuitBreakerError> {
        if self.window_capacity == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "滑动窗口容量必须大于 0",
            )));
        }
        if self.window_duration_us == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "滑动窗口时间跨度必须大于 0 微秒",
            )));
        }
        if self.recovery_load_ratio_permille == 0
            || self.recovery_load_ratio_permille >= self.high_load_ratio_permille
        {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "恢复负载阈值必须大于 0 且严格小于高负载阈值",
            )));
        }
        if self.high_load_ratio_permille >= self.critical_load_ratio_permille
            || self.critical_load_ratio_permille > 2000
        {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "高负载阈值必须小于临界负载阈值，且临界阈值不得超过 2000‰",
            )));
        }
        if self.trip_consecutive_xruns == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "连续 XRun 熔断阈值必须大于 0",
            )));
        }
        if self.trip_window_xrun_count == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "窗口累计 XRun 熔断阈值必须大于 0",
            )));
        }
        if self.trip_sustained_high_load_samples == 0
            || self.trip_sustained_high_load_samples > self.window_capacity
        {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "持续高负载样本阈值必须介于 1 与窗口容量之间",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CooldownBackoffConfig {
    pub initial_cooldown_us: u64,
    pub max_cooldown_us: u64,
    pub backoff_multiplier_num: u32,
    pub backoff_multiplier_den: u32,
    pub half_open_probe_samples: u32,
    pub stable_reset_samples: u32,
}

impl Default for CooldownBackoffConfig {
    fn default() -> Self {
        Self {
            initial_cooldown_us: DEFAULT_INITIAL_COOLDOWN_US,
            max_cooldown_us: DEFAULT_MAX_COOLDOWN_US,
            backoff_multiplier_num: DEFAULT_BACKOFF_NUM,
            backoff_multiplier_den: DEFAULT_BACKOFF_DEN,
            half_open_probe_samples: DEFAULT_HALF_OPEN_PROBE_SAMPLES,
            stable_reset_samples: DEFAULT_STABLE_RESET_SAMPLES,
        }
    }
}

impl CooldownBackoffConfig {
    pub fn validate(&self) -> Result<(), CircuitBreakerError> {
        if self.initial_cooldown_us == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "初始冷却时长必须大于 0 微秒",
            )));
        }
        if self.max_cooldown_us < self.initial_cooldown_us {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "最大冷却时长不得小于初始冷却时长",
            )));
        }
        if self.backoff_multiplier_den == 0
            || self.backoff_multiplier_num < self.backoff_multiplier_den
        {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "退避倍率分母必须大于 0，且倍率不得小于 1",
            )));
        }
        if self.half_open_probe_samples == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "半开探测所需连续稳定样本数必须大于 0",
            )));
        }
        if self.stable_reset_samples == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "闭合稳定重置退避所需样本数必须大于 0",
            )));
        }
        Ok(())
    }

    pub fn cooldown_for_level(&self, level: u32) -> u64 {
        let mut current = self.initial_cooldown_us;
        let steps = level.saturating_sub(1);
        for _ in 0..steps {
            let scaled = u128::from(current)
                .saturating_mul(u128::from(self.backoff_multiplier_num))
                / u128::from(self.backoff_multiplier_den);
            let bounded = if scaled > u128::from(self.max_cooldown_us) {
                self.max_cooldown_us
            } else {
                scaled as u64
            };
            current = bounded;
            if current >= self.max_cooldown_us {
                return self.max_cooldown_us;
            }
        }
        current.min(self.max_cooldown_us)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitBreakerConfig {
    pub window: SlidingWindowConfig,
    pub backoff: CooldownBackoffConfig,
    pub max_transition_history: usize,
    pub attribution_top_n: usize,
    pub step_down_recovery: bool,
}

impl Default for CircuitBreakerConfig {
    fn default() -> Self {
        Self {
            window: SlidingWindowConfig::default(),
            backoff: CooldownBackoffConfig::default(),
            max_transition_history: DEFAULT_MAX_TRANSITION_HISTORY,
            attribution_top_n: DEFAULT_ATTRIBUTION_TOP_N,
            step_down_recovery: true,
        }
    }
}

impl CircuitBreakerConfig {
    pub fn validate(&self) -> Result<(), CircuitBreakerError> {
        self.window.validate()?;
        self.backoff.validate()?;
        if self.max_transition_history == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "状态迁移历史容量必须大于 0",
            )));
        }
        if self.attribution_top_n == 0 {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "过载归因榜单条目上限必须大于 0",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNodeSpec {
    pub track_id: String,
    pub display_name: String,
    pub priority: TrackPriority,
    pub is_solo: bool,
    pub is_armed: bool,
    pub estimated_cost_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectNodeSpec {
    pub effect_id: String,
    pub track_id: String,
    pub display_name: String,
    pub role: EffectRole,
    pub estimated_cost_permille: u16,
    pub bypass_safe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioCallbackSample {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub budget_us: u32,
    pub dsp_elapsed_us: u32,
    pub xrun_count: u32,
    pub track_loads_us: BTreeMap<String, u32>,
    pub effect_loads_us: BTreeMap<String, u32>,
}

impl AudioCallbackSample {
    pub fn load_ratio_permille(&self) -> u16 {
        if self.budget_us == 0 {
            return 2000;
        }
        let ratio = u64::from(self.dsp_elapsed_us).saturating_mul(1000) / u64::from(self.budget_us);
        if ratio > 2000 { 2000 } else { ratio as u16 }
    }

    pub fn effective_xruns(&self) -> u32 {
        if self.xrun_count > 0 {
            self.xrun_count
        } else if self.dsp_elapsed_us > self.budget_us {
            1
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlidingWindowMetrics {
    pub sample_count: usize,
    pub avg_load_permille: u16,
    pub peak_load_permille: u16,
    pub p95_load_permille: u16,
    pub window_xrun_total: u32,
    pub consecutive_xrun_callbacks: u32,
    pub high_load_sample_count: usize,
    pub critical_load_sample_count: usize,
    pub window_span_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShedActionPlan {
    pub stage: ShedStage,
    pub bypassed_effects: BTreeSet<String>,
    pub muted_tracks: BTreeSet<String>,
    pub global_output_muted: bool,
    pub estimated_relief_permille: u16,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionItem {
    pub entity_id: String,
    pub entity_kind: AttributionKind,
    pub display_name: String,
    pub avg_us: u32,
    pub peak_us: u32,
    pub share_permille: u16,
    pub currently_shed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRecord {
    pub sequence: u64,
    pub timestamp_us: u64,
    pub from_state: BreakerState,
    pub to_state: BreakerState,
    pub from_stage: ShedStage,
    pub to_stage: ShedStage,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationOutcome {
    pub state: BreakerState,
    pub shed_stage: ShedStage,
    pub action_plan: ShedActionPlan,
    pub metrics: SlidingWindowMetrics,
    pub trip_reason: Option<TripReason>,
    pub state_changed: bool,
    pub stage_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverloadDiagnosticReport {
    pub state: BreakerState,
    pub shed_stage: ShedStage,
    pub metrics: SlidingWindowMetrics,
    pub trip_count: u64,
    pub backoff_level: u32,
    pub active_cooldown_us: u64,
    pub open_until_us: Option<u64>,
    pub half_open_success_streak: u32,
    pub half_open_required_streak: u32,
    pub top_tracks: Vec<AttributionItem>,
    pub top_effects: Vec<AttributionItem>,
    pub recent_transitions: Vec<TransitionRecord>,
    pub headline_zh: String,
    pub recommendations_zh: Vec<String>,
}

#[derive(Debug, Clone)]
struct WindowEntry {
    timestamp_us: u64,
    load_permille: u16,
    xruns: u32,
    track_loads_us: BTreeMap<String, u32>,
    effect_loads_us: BTreeMap<String, u32>,
}

#[derive(Debug, Clone)]
pub struct XrunOverloadCircuitBreaker {
    config: CircuitBreakerConfig,
    tracks: BTreeMap<String, TrackNodeSpec>,
    effects: BTreeMap<String, EffectNodeSpec>,
    window: VecDeque<WindowEntry>,
    state: BreakerState,
    shed_stage: ShedStage,
    last_sequence: Option<u64>,
    last_timestamp_us: Option<u64>,
    consecutive_xrun_callbacks: u32,
    trip_count: u64,
    backoff_level: u32,
    active_cooldown_us: u64,
    open_until_us: Option<u64>,
    half_open_success_streak: u32,
    closed_stable_streak: u32,
    transitions: VecDeque<TransitionRecord>,
}

impl XrunOverloadCircuitBreaker {
    pub fn new(config: CircuitBreakerConfig) -> Result<Self, CircuitBreakerError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            effects: BTreeMap::new(),
            window: VecDeque::new(),
            state: BreakerState::Closed,
            shed_stage: ShedStage::None,
            last_sequence: None,
            last_timestamp_us: None,
            consecutive_xrun_callbacks: 0,
            trip_count: 0,
            backoff_level: 0,
            active_cooldown_us: 0,
            open_until_us: None,
            half_open_success_streak: 0,
            closed_stable_streak: 0,
            transitions: VecDeque::new(),
        })
    }

    pub fn config(&self) -> &CircuitBreakerConfig {
        &self.config
    }

    pub fn state(&self) -> BreakerState {
        self.state
    }

    pub fn shed_stage(&self) -> ShedStage {
        self.shed_stage
    }

    pub fn trip_count(&self) -> u64 {
        self.trip_count
    }

    pub fn backoff_level(&self) -> u32 {
        self.backoff_level
    }

    pub fn register_track(&mut self, spec: TrackNodeSpec) -> Result<(), CircuitBreakerError> {
        if spec.track_id.trim().is_empty() {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "轨道标识不能为空",
            )));
        }
        if self.tracks.contains_key(&spec.track_id) {
            return Err(CircuitBreakerError::DuplicateTrackId(spec.track_id));
        }
        self.tracks.insert(spec.track_id.clone(), spec);
        Ok(())
    }

    pub fn register_effect(&mut self, spec: EffectNodeSpec) -> Result<(), CircuitBreakerError> {
        if spec.effect_id.trim().is_empty() {
            return Err(CircuitBreakerError::InvalidConfig(String::from(
                "效果器标识不能为空",
            )));
        }
        if self.effects.contains_key(&spec.effect_id) {
            return Err(CircuitBreakerError::DuplicateEffectId(spec.effect_id));
        }
        if !self.tracks.contains_key(&spec.track_id) {
            return Err(CircuitBreakerError::UnknownTrackForEffect {
                effect_id: spec.effect_id,
                track_id: spec.track_id,
            });
        }
        self.effects.insert(spec.effect_id.clone(), spec);
        Ok(())
    }

    pub fn set_track_solo(
        &mut self,
        track_id: &str,
        is_solo: bool,
    ) -> Result<(), CircuitBreakerError> {
        let Some(track) = self.tracks.get_mut(track_id) else {
            return Err(CircuitBreakerError::InvalidConfig(format!(
                "未找到指定轨道：{track_id}"
            )));
        };
        track.is_solo = is_solo;
        Ok(())
    }

    pub fn observe_callback(
        &mut self,
        sample: AudioCallbackSample,
    ) -> Result<EvaluationOutcome, CircuitBreakerError> {
        if sample.budget_us == 0 {
            return Err(CircuitBreakerError::InvalidSample(String::from(
                "回调预算时长必须大于 0 微秒",
            )));
        }
        if let Some(prev_seq) = self.last_sequence {
            if sample.sequence <= prev_seq {
                return Err(CircuitBreakerError::NonMonotonicSequence {
                    previous: prev_seq,
                    current: sample.sequence,
                });
            }
        }
        if let Some(prev_ts) = self.last_timestamp_us {
            if sample.timestamp_us < prev_ts {
                return Err(CircuitBreakerError::NonMonotonicTimestamp {
                    previous_us: prev_ts,
                    current_us: sample.timestamp_us,
                });
            }
        }

        let prev_state = self.state;
        let prev_stage = self.shed_stage;

        let load_permille = sample.load_ratio_permille();
        let xruns = sample.effective_xruns();
        if xruns > 0 {
            self.consecutive_xrun_callbacks = self.consecutive_xrun_callbacks.saturating_add(1);
        } else {
            self.consecutive_xrun_callbacks = 0;
        }

        self.last_sequence = Some(sample.sequence);
        self.last_timestamp_us = Some(sample.timestamp_us);

        self.push_window_entry(WindowEntry {
            timestamp_us: sample.timestamp_us,
            load_permille,
            xruns,
            track_loads_us: sample.track_loads_us,
            effect_loads_us: sample.effect_loads_us,
        });

        let metrics = self.compute_metrics();
        let mut trip_reason: Option<TripReason> = None;

        match self.state {
            BreakerState::Closed => {
                if let Some(reason) = self.detect_trip_reason(load_permille, &metrics) {
                    let target_stage = self.initial_stage_for_reason(&reason);
                    self.enter_open_state(
                        sample.sequence,
                        sample.timestamp_us,
                        target_stage,
                        reason.describe_zh(),
                    );
                    trip_reason = Some(reason);
                } else if xruns == 0
                    && load_permille <= self.config.window.recovery_load_ratio_permille
                {
                    self.closed_stable_streak = self.closed_stable_streak.saturating_add(1);
                    if self.backoff_level > 0
                        && self.closed_stable_streak >= self.config.backoff.stable_reset_samples
                    {
                        self.backoff_level = 0;
                        self.active_cooldown_us = 0;
                        self.closed_stable_streak = 0;
                    }
                } else {
                    self.closed_stable_streak = 0;
                }
            }
            BreakerState::Open => {
                let cooldown_elapsed = match self.open_until_us {
                    Some(deadline) => sample.timestamp_us >= deadline,
                    None => true,
                };
                if cooldown_elapsed {
                    self.state = BreakerState::HalfOpen;
                    self.open_until_us = None;
                    self.half_open_success_streak = 0;
                    self.record_transition(
                        sample.sequence,
                        sample.timestamp_us,
                        prev_state,
                        self.state,
                        prev_stage,
                        self.shed_stage,
                        String::from("冷却退避期满，进入半开探测阶段"),
                    );
                    let probe_failed = self.evaluate_half_open_sample(
                        sample.sequence,
                        sample.timestamp_us,
                        load_permille,
                        xruns,
                    );
                    if let Some(reason) = probe_failed {
                        trip_reason = Some(reason);
                    }
                } else if self.should_escalate_while_open(load_permille, xruns) {
                    let next_stage = self.shed_stage.escalate();
                    if next_stage != self.shed_stage {
                        let reason = match self.detect_trip_reason(load_permille, &metrics) {
                            Some(found) => found,
                            None => TripReason::CriticalDspSpike {
                                peak_load_permille: load_permille,
                                threshold_permille: self.config.window.critical_load_ratio_permille,
                            },
                        };
                        self.shed_stage = next_stage;
                        self.backoff_level = self.backoff_level.saturating_add(1);
                        let cooldown = self.config.backoff.cooldown_for_level(self.backoff_level);
                        self.active_cooldown_us = cooldown;
                        self.open_until_us = Some(sample.timestamp_us.saturating_add(cooldown));
                        self.record_transition(
                            sample.sequence,
                            sample.timestamp_us,
                            BreakerState::Open,
                            BreakerState::Open,
                            prev_stage,
                            self.shed_stage,
                            format!("熔断期内仍持续过载，升级降载档位：{}", reason.describe_zh()),
                        );
                        trip_reason = Some(reason);
                    }
                }
            }
            BreakerState::HalfOpen => {
                if let Some(reason) = self.evaluate_half_open_sample(
                    sample.sequence,
                    sample.timestamp_us,
                    load_permille,
                    xruns,
                ) {
                    trip_reason = Some(reason);
                }
            }
        }

        let action_plan = self.build_shed_action_plan(self.shed_stage);

        Ok(EvaluationOutcome {
            state: self.state,
            shed_stage: self.shed_stage,
            action_plan,
            metrics,
            trip_reason,
            state_changed: self.state != prev_state,
            stage_changed: self.shed_stage != prev_stage,
        })
    }

    pub fn manual_reset(
        &mut self,
        sequence: u64,
        timestamp_us: u64,
    ) -> Result<(), CircuitBreakerError> {
        if let Some(prev_seq) = self.last_sequence {
            if sequence <= prev_seq {
                return Err(CircuitBreakerError::NonMonotonicSequence {
                    previous: prev_seq,
                    current: sequence,
                });
            }
        }
        if let Some(prev_ts) = self.last_timestamp_us {
            if timestamp_us < prev_ts {
                return Err(CircuitBreakerError::NonMonotonicTimestamp {
                    previous_us: prev_ts,
                    current_us: timestamp_us,
                });
            }
        }

        let from_state = self.state;
        let from_stage = self.shed_stage;
        self.last_sequence = Some(sequence);
        self.last_timestamp_us = Some(timestamp_us);
        self.state = BreakerState::Closed;
        self.shed_stage = ShedStage::None;
        self.consecutive_xrun_callbacks = 0;
        self.backoff_level = 0;
        self.active_cooldown_us = 0;
        self.open_until_us = None;
        self.half_open_success_streak = 0;
        self.closed_stable_streak = 0;

        if from_state != BreakerState::Closed || from_stage != ShedStage::None {
            self.record_transition(
                sequence,
                timestamp_us,
                from_state,
                BreakerState::Closed,
                from_stage,
                ShedStage::None,
                String::from("人工复位断路器并解除全部降载保护"),
            );
        }
        Ok(())
    }

    pub fn build_shed_action_plan(&self, stage: ShedStage) -> ShedActionPlan {
        let mut bypassed_effects = BTreeSet::new();
        let mut muted_tracks = BTreeSet::new();
        let mut relief: u32 = 0;

        if stage >= ShedStage::Stage1BypassNonCriticalEffects {
            for effect in self.effects.values() {
                if effect.bypass_safe && effect.role.is_non_critical() {
                    bypassed_effects.insert(effect.effect_id.clone());
                    relief = relief.saturating_add(u32::from(effect.estimated_cost_permille));
                }
            }
        }

        if stage >= ShedStage::Stage2MuteNonSoloTracks {
            let has_non_critical_tracks = self.tracks.values().any(|t| {
                !t.is_solo
                    && matches!(
                        t.priority,
                        TrackPriority::StandardTrack | TrackPriority::AuxiliarySend
                    )
            });
            for track in self.tracks.values() {
                if track.is_solo
                    || track.priority == TrackPriority::MasterBus
                    || track.priority == TrackPriority::SoloTrack
                {
                    continue;
                }
                let should_mute = match track.priority {
                    TrackPriority::StandardTrack | TrackPriority::AuxiliarySend => true,
                    TrackPriority::CriticalBus => !has_non_critical_tracks,
                    TrackPriority::MasterBus | TrackPriority::SoloTrack => false,
                };
                if should_mute {
                    muted_tracks.insert(track.track_id.clone());
                    relief = relief.saturating_add(u32::from(track.estimated_cost_permille));
                }
            }
        }

        let global_output_muted = stage == ShedStage::Stage3GlobalProtectiveMute;
        if global_output_muted {
            for track in self.tracks.values() {
                if muted_tracks.insert(track.track_id.clone()) {
                    relief = relief.saturating_add(u32::from(track.estimated_cost_permille));
                }
            }
        }

        let estimated_relief_permille = if relief > 1000 { 1000 } else { relief as u16 };
        let summary_zh = match stage {
            ShedStage::None => String::from("音频引擎满载运行，未启用降载措施"),
            ShedStage::Stage1BypassNonCriticalEffects => format!(
                "一级降载已生效：旁路 {} 个非关键效果器，预计释放 {}‰ DSP 负载",
                bypassed_effects.len(),
                estimated_relief_permille
            ),
            ShedStage::Stage2MuteNonSoloTracks => format!(
                "二级降载已生效：旁路 {} 个非关键效果器并静默 {} 条非独奏轨道，预计释放 {}‰ DSP 负载",
                bypassed_effects.len(),
                muted_tracks.len(),
                estimated_relief_permille
            ),
            ShedStage::Stage3GlobalProtectiveMute => format!(
                "三级全局保护静音已生效：旁路 {} 个非关键效果器、静默全部 {} 条轨道并切断主输出防爆音",
                bypassed_effects.len(),
                muted_tracks.len()
            ),
        };

        ShedActionPlan {
            stage,
            bypassed_effects,
            muted_tracks,
            global_output_muted,
            estimated_relief_permille,
            summary_zh,
        }
    }

    pub fn build_diagnostic_report(&self) -> OverloadDiagnosticReport {
        let metrics = self.compute_metrics();
        let plan = self.build_shed_action_plan(self.shed_stage);
        let top_tracks = self.compute_track_attribution(&plan.muted_tracks);
        let top_effects = self.compute_effect_attribution(&plan.bypassed_effects);
        let recent_transitions: Vec<TransitionRecord> = self.transitions.iter().cloned().collect();

        let headline_zh = format!(
            "断路器状态：{}｜当前降载：{}｜窗口平均负载 {}‰（峰值 {}‰，P95 {}‰）｜窗口 XRun {} 次（连续 {} 次）",
            self.state.label_zh(),
            self.shed_stage.label_zh(),
            metrics.avg_load_permille,
            metrics.peak_load_permille,
            metrics.p95_load_permille,
            metrics.window_xrun_total,
            metrics.consecutive_xrun_callbacks
        );

        let mut recommendations_zh = Vec::new();
        if self.shed_stage == ShedStage::Stage3GlobalProtectiveMute {
            recommendations_zh.push(String::from(
                "已触发全局保护静音，建议立即增大音频缓冲区或冻结高耗能轨道后再解除静音",
            ));
        } else if self.shed_stage == ShedStage::Stage2MuteNonSoloTracks {
            recommendations_zh.push(String::from(
                "已静默非独奏轨道以保底实时音频，建议优先检查高占比轨道或启用离线冻结",
            ));
        } else if self.shed_stage == ShedStage::Stage1BypassNonCriticalEffects {
            recommendations_zh.push(String::from(
                "已自动旁路非关键混响与修饰效果器，建议降低卷积混响采样精度或减少并行效果链",
            ));
        }

        if let Some(top_effect) = top_effects.first() {
            recommendations_zh.push(format!(
                "首要高耗能效果器：{}（{}），平均耗时 {} 微秒，占比 {}‰",
                top_effect.display_name,
                top_effect.entity_id,
                top_effect.avg_us,
                top_effect.share_permille
            ));
        }
        if let Some(top_track) = top_tracks.first() {
            recommendations_zh.push(format!(
                "首要高耗能轨道：{}（{}），平均耗时 {} 微秒，占比 {}‰",
                top_track.display_name,
                top_track.entity_id,
                top_track.avg_us,
                top_track.share_permille
            ));
        }
        if recommendations_zh.is_empty() {
            recommendations_zh.push(String::from("当前 DSP 负载与实时回调稳定，无须人工干预"));
        }

        OverloadDiagnosticReport {
            state: self.state,
            shed_stage: self.shed_stage,
            metrics,
            trip_count: self.trip_count,
            backoff_level: self.backoff_level,
            active_cooldown_us: self.active_cooldown_us,
            open_until_us: self.open_until_us,
            half_open_success_streak: self.half_open_success_streak,
            half_open_required_streak: self.config.backoff.half_open_probe_samples,
            top_tracks,
            top_effects,
            recent_transitions,
            headline_zh,
            recommendations_zh,
        }
    }

    fn push_window_entry(&mut self, entry: WindowEntry) {
        let latest_ts = entry.timestamp_us;
        self.window.push_back(entry);

        while self.window.len() > self.config.window.window_capacity {
            self.window.pop_front();
        }
        let cutoff = latest_ts.saturating_sub(self.config.window.window_duration_us);
        while let Some(front) = self.window.front() {
            if front.timestamp_us < cutoff {
                self.window.pop_front();
            } else {
                break;
            }
        }
    }

    fn compute_metrics(&self) -> SlidingWindowMetrics {
        let sample_count = self.window.len();
        if sample_count == 0 {
            return SlidingWindowMetrics {
                consecutive_xrun_callbacks: self.consecutive_xrun_callbacks,
                ..SlidingWindowMetrics::default()
            };
        }

        let mut loads = Vec::with_capacity(sample_count);
        let mut load_sum: u64 = 0;
        let mut peak_load_permille: u16 = 0;
        let mut window_xrun_total: u32 = 0;
        let mut high_load_sample_count: usize = 0;
        let mut critical_load_sample_count: usize = 0;

        for entry in &self.window {
            loads.push(entry.load_permille);
            load_sum = load_sum.saturating_add(u64::from(entry.load_permille));
            if entry.load_permille > peak_load_permille {
                peak_load_permille = entry.load_permille;
            }
            window_xrun_total = window_xrun_total.saturating_add(entry.xruns);
            if entry.load_permille >= self.config.window.high_load_ratio_permille {
                high_load_sample_count += 1;
            }
            if entry.load_permille >= self.config.window.critical_load_ratio_permille {
                critical_load_sample_count += 1;
            }
        }

        loads.sort_unstable();
        let p95_idx = ((sample_count.saturating_mul(95)) + 99) / 100;
        let clamped_idx = p95_idx
            .saturating_sub(1)
            .min(sample_count.saturating_sub(1));
        let p95_load_permille = loads[clamped_idx];
        let avg_load_permille = (load_sum / (sample_count as u64)) as u16;

        let window_span_us = match (self.window.front(), self.window.back()) {
            (Some(first), Some(last)) => last.timestamp_us.saturating_sub(first.timestamp_us),
            _ => 0,
        };

        SlidingWindowMetrics {
            sample_count,
            avg_load_permille,
            peak_load_permille,
            p95_load_permille,
            window_xrun_total,
            consecutive_xrun_callbacks: self.consecutive_xrun_callbacks,
            high_load_sample_count,
            critical_load_sample_count,
            window_span_us,
        }
    }

    fn detect_trip_reason(
        &self,
        load_permille: u16,
        metrics: &SlidingWindowMetrics,
    ) -> Option<TripReason> {
        if self.consecutive_xrun_callbacks >= self.config.window.trip_consecutive_xruns {
            return Some(TripReason::ConsecutiveXRuns {
                count: self.consecutive_xrun_callbacks,
                threshold: self.config.window.trip_consecutive_xruns,
            });
        }
        if metrics.window_xrun_total >= self.config.window.trip_window_xrun_count {
            return Some(TripReason::WindowXRunBurst {
                total: metrics.window_xrun_total,
                threshold: self.config.window.trip_window_xrun_count,
            });
        }
        if load_permille >= self.config.window.critical_load_ratio_permille {
            return Some(TripReason::CriticalDspSpike {
                peak_load_permille: load_permille,
                threshold_permille: self.config.window.critical_load_ratio_permille,
            });
        }
        if metrics.high_load_sample_count >= self.config.window.trip_sustained_high_load_samples {
            return Some(TripReason::SustainedDspOverload {
                high_samples: metrics.high_load_sample_count,
                avg_load_permille: metrics.avg_load_permille,
                threshold_permille: self.config.window.high_load_ratio_permille,
            });
        }
        None
    }

    fn initial_stage_for_reason(&self, reason: &TripReason) -> ShedStage {
        match reason {
            TripReason::CriticalDspSpike {
                peak_load_permille, ..
            } if *peak_load_permille >= 1200 => ShedStage::Stage2MuteNonSoloTracks,
            _ => ShedStage::Stage1BypassNonCriticalEffects,
        }
    }

    fn should_escalate_while_open(&self, load_permille: u16, xruns: u32) -> bool {
        xruns > 0 || load_permille >= self.config.window.critical_load_ratio_permille
    }

    fn enter_open_state(
        &mut self,
        sequence: u64,
        timestamp_us: u64,
        target_stage: ShedStage,
        reason_zh: String,
    ) {
        let from_state = self.state;
        let from_stage = self.shed_stage;
        self.trip_count = self.trip_count.saturating_add(1);
        self.backoff_level = self.backoff_level.saturating_add(1);
        let cooldown = self.config.backoff.cooldown_for_level(self.backoff_level);
        self.active_cooldown_us = cooldown;
        self.open_until_us = Some(timestamp_us.saturating_add(cooldown));
        self.state = BreakerState::Open;
        self.shed_stage = target_stage;
        self.half_open_success_streak = 0;
        self.closed_stable_streak = 0;
        self.record_transition(
            sequence,
            timestamp_us,
            from_state,
            self.state,
            from_stage,
            self.shed_stage,
            reason_zh,
        );
    }

    fn evaluate_half_open_sample(
        &mut self,
        sequence: u64,
        timestamp_us: u64,
        load_permille: u16,
        xruns: u32,
    ) -> Option<TripReason> {
        if xruns > 0 || load_permille >= self.config.window.high_load_ratio_permille {
            let reason = TripReason::HalfOpenProbeFailed {
                load_permille,
                xruns,
            };
            let escalated = self.shed_stage.escalate();
            self.enter_open_state(sequence, timestamp_us, escalated, reason.describe_zh());
            return Some(reason);
        }

        if load_permille <= self.config.window.recovery_load_ratio_permille {
            self.half_open_success_streak = self.half_open_success_streak.saturating_add(1);
            if self.half_open_success_streak >= self.config.backoff.half_open_probe_samples {
                let from_state = self.state;
                let from_stage = self.shed_stage;
                let next_stage = if self.config.step_down_recovery {
                    self.shed_stage.step_down()
                } else {
                    ShedStage::None
                };
                self.shed_stage = next_stage;
                self.half_open_success_streak = 0;

                if next_stage == ShedStage::None {
                    self.state = BreakerState::Closed;
                    self.closed_stable_streak = 0;
                    self.record_transition(
                        sequence,
                        timestamp_us,
                        from_state,
                        BreakerState::Closed,
                        from_stage,
                        ShedStage::None,
                        String::from("半开探测连续达标，自动回切至闭合正常状态并解除降载"),
                    );
                } else {
                    self.record_transition(
                        sequence,
                        timestamp_us,
                        from_state,
                        BreakerState::HalfOpen,
                        from_stage,
                        next_stage,
                        format!(
                            "半开探测连续达标，逐级回退降载至「{}」并继续观察",
                            next_stage.label_zh()
                        ),
                    );
                }
            }
        } else {
            self.half_open_success_streak = 0;
        }
        None
    }

    fn record_transition(
        &mut self,
        sequence: u64,
        timestamp_us: u64,
        from_state: BreakerState,
        to_state: BreakerState,
        from_stage: ShedStage,
        to_stage: ShedStage,
        reason_zh: String,
    ) {
        self.transitions.push_back(TransitionRecord {
            sequence,
            timestamp_us,
            from_state,
            to_state,
            from_stage,
            to_stage,
            reason_zh,
        });
        while self.transitions.len() > self.config.max_transition_history {
            self.transitions.pop_front();
        }
    }

    fn compute_track_attribution(&self, muted_tracks: &BTreeSet<String>) -> Vec<AttributionItem> {
        let mut totals: BTreeMap<String, (u64, u32, usize)> = BTreeMap::new();
        let mut grand_total: u64 = 0;

        for entry in &self.window {
            for (track_id, &us) in &entry.track_loads_us {
                grand_total = grand_total.saturating_add(u64::from(us));
                let slot = totals.entry(track_id.clone()).or_insert((0, 0, 0));
                slot.0 = slot.0.saturating_add(u64::from(us));
                if us > slot.1 {
                    slot.1 = us;
                }
                slot.2 += 1;
            }
        }

        self.rank_attribution(totals, grand_total, AttributionKind::Track, muted_tracks)
    }

    fn compute_effect_attribution(
        &self,
        bypassed_effects: &BTreeSet<String>,
    ) -> Vec<AttributionItem> {
        let mut totals: BTreeMap<String, (u64, u32, usize)> = BTreeMap::new();
        let mut grand_total: u64 = 0;

        for entry in &self.window {
            for (effect_id, &us) in &entry.effect_loads_us {
                grand_total = grand_total.saturating_add(u64::from(us));
                let slot = totals.entry(effect_id.clone()).or_insert((0, 0, 0));
                slot.0 = slot.0.saturating_add(u64::from(us));
                if us > slot.1 {
                    slot.1 = us;
                }
                slot.2 += 1;
            }
        }

        self.rank_attribution(
            totals,
            grand_total,
            AttributionKind::Effect,
            bypassed_effects,
        )
    }

    fn rank_attribution(
        &self,
        totals: BTreeMap<String, (u64, u32, usize)>,
        grand_total: u64,
        kind: AttributionKind,
        shed_set: &BTreeSet<String>,
    ) -> Vec<AttributionItem> {
        let mut items: Vec<AttributionItem> = totals
            .into_iter()
            .map(|(entity_id, (sum_us, peak_us, count))| {
                let avg_us = if count == 0 {
                    0
                } else {
                    (sum_us / (count as u64)) as u32
                };
                let share_permille = if grand_total == 0 {
                    0
                } else {
                    ((sum_us.saturating_mul(1000)) / grand_total).min(1000) as u16
                };
                let display_name = match kind {
                    AttributionKind::Track => match self.tracks.get(&entity_id) {
                        Some(t) => t.display_name.clone(),
                        None => entity_id.clone(),
                    },
                    AttributionKind::Effect => match self.effects.get(&entity_id) {
                        Some(e) => e.display_name.clone(),
                        None => entity_id.clone(),
                    },
                };
                AttributionItem {
                    currently_shed: shed_set.contains(&entity_id),
                    entity_id,
                    entity_kind: kind,
                    display_name,
                    avg_us,
                    peak_us,
                    share_permille,
                }
            })
            .collect();

        items.sort_by(|a, b| {
            b.avg_us
                .cmp(&a.avg_us)
                .then_with(|| b.peak_us.cmp(&a.peak_us))
                .then_with(|| a.entity_id.cmp(&b.entity_id))
        });
        items.truncate(self.config.attribution_top_n);
        items
    }
}

#[cfg(test)]
mod tests;
