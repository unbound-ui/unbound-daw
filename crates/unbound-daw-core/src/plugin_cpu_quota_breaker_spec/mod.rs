use std::collections::BTreeMap;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_AUDIT_EVENTS: usize = 64;
const MAX_PLUGIN_ID_LEN: usize = 96;
const BPS_SCALE: u64 = 10_000;
const MICROS_PER_SECOND: u64 = 1_000_000;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuotaTier {
    Lightweight,
    Standard,
    HeavyDsp,
    OfflineOnly,
}

impl QuotaTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lightweight => "轻量插件",
            Self::Standard => "标准插件",
            Self::HeavyDsp => "高算力处理",
            Self::OfflineOnly => "仅离线渲染",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreakerState {
    Closed,
    Warning,
    Open,
    HalfOpen,
    Isolated,
}

impl BreakerState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "正常运行",
            Self::Warning => "负载预警",
            Self::Open => "熔断旁通",
            Self::HalfOpen => "半开探测",
            Self::Isolated => "故障隔离",
        }
    }

    pub fn is_bypassing(self) -> bool {
        matches!(self, Self::Open | Self::Isolated)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakerAction {
    Allow,
    WarnAndAllow,
    SafeBypass,
    ProbeAllow,
    IsolatePlugin,
}

impl BreakerAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Allow => "放行处理",
            Self::WarnAndAllow => "预警放行",
            Self::SafeBypass => "安全旁通",
            Self::ProbeAllow => "探测放行",
            Self::IsolatePlugin => "强制隔离",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TripReason {
    None,
    ConsecutiveCpuOverrun,
    HardCpuSpike,
    RealtimeHeapAllocation,
    ParamEventFlood,
    NonFiniteOutputStorm,
    ManualTrip,
}

impl TripReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无异常",
            Self::ConsecutiveCpuOverrun => "连续超时超配额",
            Self::HardCpuSpike => "单块算力尖峰",
            Self::RealtimeHeapAllocation => "实时线程堆分配",
            Self::ParamEventFlood => "参数事件洪峰",
            Self::NonFiniteOutputStorm => "非法浮点输出风暴",
            Self::ManualTrip => "手动触发熔断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuotaBreakerError {
    EmptyPluginId,
    PluginIdTooLong,
    InvalidBudgetUs,
    InvalidRatioRange,
    InvalidThresholdOrder,
    InvalidCounterConfig,
    InvalidEmaWeight,
    InvalidSampleRate,
    InvalidBlockFrames,
    DuplicatePluginId,
    PluginNotFound,
    InvalidClusterBudget,
    EmptyManualTripReason,
    NonMonotonicBlockSequence,
}

impl fmt::Display for QuotaBreakerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::EmptyPluginId => "插件标识不能为空",
            Self::PluginIdTooLong => "插件标识长度超出上限",
            Self::InvalidBudgetUs => "单块处理器时间预算必须大于零",
            Self::InvalidRatioRange => "配额比例阈值超出有效范围",
            Self::InvalidThresholdOrder => "预警、熔断与硬中止阈值必须满足递增关系",
            Self::InvalidCounterConfig => "熔断计数、冷却或探测参数必须大于零",
            Self::InvalidEmaWeight => "平滑权重必须在有效区间内",
            Self::InvalidSampleRate => "采样率必须大于零",
            Self::InvalidBlockFrames => "音频块帧数必须大于零",
            Self::DuplicatePluginId => "注册表中已存在同名插件熔断器",
            Self::PluginNotFound => "未找到对应的插件熔断器",
            Self::InvalidClusterBudget => "集群总处理器时间预算必须大于零",
            Self::EmptyManualTripReason => "手动熔断原因不能为无异常",
            Self::NonMonotonicBlockSequence => "音频块序号必须严格递增",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for QuotaBreakerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuQuotaPolicy {
    pub tier: QuotaTier,
    pub budget_us_per_block: u64,
    pub warning_ratio_bps: u16,
    pub trip_ratio_bps: u16,
    pub hard_abort_ratio_bps: u16,
    pub max_consecutive_overruns: u32,
    pub cooldown_blocks: u32,
    pub probe_success_required: u32,
    pub max_open_trips_before_isolate: u32,
    pub max_heap_alloc_bytes_per_block: u64,
    pub max_param_events_per_block: u32,
    pub max_non_finite_outputs_per_block: u32,
    pub ema_alpha_bps: u16,
}

impl CpuQuotaPolicy {
    pub fn validate(&self) -> Result<(), QuotaBreakerError> {
        if self.budget_us_per_block == 0 {
            return Err(QuotaBreakerError::InvalidBudgetUs);
        }
        if self.warning_ratio_bps == 0
            || self.trip_ratio_bps == 0
            || self.hard_abort_ratio_bps == 0
            || self.warning_ratio_bps > 50_000
            || self.trip_ratio_bps > 50_000
            || self.hard_abort_ratio_bps > 50_000
        {
            return Err(QuotaBreakerError::InvalidRatioRange);
        }
        if self.warning_ratio_bps > self.trip_ratio_bps
            || self.trip_ratio_bps > self.hard_abort_ratio_bps
        {
            return Err(QuotaBreakerError::InvalidThresholdOrder);
        }
        if self.max_consecutive_overruns == 0
            || self.cooldown_blocks == 0
            || self.probe_success_required == 0
            || self.max_open_trips_before_isolate == 0
        {
            return Err(QuotaBreakerError::InvalidCounterConfig);
        }
        if self.ema_alpha_bps == 0 || u64::from(self.ema_alpha_bps) > BPS_SCALE {
            return Err(QuotaBreakerError::InvalidEmaWeight);
        }
        Ok(())
    }
}

pub fn default_policy_for_tier(tier: QuotaTier) -> CpuQuotaPolicy {
    match tier {
        QuotaTier::Lightweight => CpuQuotaPolicy {
            tier,
            budget_us_per_block: 400,
            warning_ratio_bps: 7_500,
            trip_ratio_bps: 10_000,
            hard_abort_ratio_bps: 18_000,
            max_consecutive_overruns: 3,
            cooldown_blocks: 8,
            probe_success_required: 3,
            max_open_trips_before_isolate: 3,
            max_heap_alloc_bytes_per_block: 0,
            max_param_events_per_block: 64,
            max_non_finite_outputs_per_block: 0,
            ema_alpha_bps: 2_500,
        },
        QuotaTier::Standard => CpuQuotaPolicy {
            tier,
            budget_us_per_block: 1_200,
            warning_ratio_bps: 7_500,
            trip_ratio_bps: 10_000,
            hard_abort_ratio_bps: 16_000,
            max_consecutive_overruns: 3,
            cooldown_blocks: 12,
            probe_success_required: 4,
            max_open_trips_before_isolate: 3,
            max_heap_alloc_bytes_per_block: 0,
            max_param_events_per_block: 128,
            max_non_finite_outputs_per_block: 0,
            ema_alpha_bps: 2_000,
        },
        QuotaTier::HeavyDsp => CpuQuotaPolicy {
            tier,
            budget_us_per_block: 2_800,
            warning_ratio_bps: 8_000,
            trip_ratio_bps: 10_000,
            hard_abort_ratio_bps: 14_000,
            max_consecutive_overruns: 2,
            cooldown_blocks: 16,
            probe_success_required: 4,
            max_open_trips_before_isolate: 2,
            max_heap_alloc_bytes_per_block: 0,
            max_param_events_per_block: 256,
            max_non_finite_outputs_per_block: 0,
            ema_alpha_bps: 3_000,
        },
        QuotaTier::OfflineOnly => CpuQuotaPolicy {
            tier,
            budget_us_per_block: 15_000,
            warning_ratio_bps: 8_500,
            trip_ratio_bps: 11_000,
            hard_abort_ratio_bps: 20_000,
            max_consecutive_overruns: 5,
            cooldown_blocks: 4,
            probe_success_required: 2,
            max_open_trips_before_isolate: 4,
            max_heap_alloc_bytes_per_block: 65_536,
            max_param_events_per_block: 1_024,
            max_non_finite_outputs_per_block: 0,
            ema_alpha_bps: 2_000,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockUsageSample {
    pub block_seq: u64,
    pub elapsed_us: u64,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub heap_alloc_bytes: u64,
    pub param_events: u32,
    pub non_finite_outputs: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerDecision {
    pub state: BreakerState,
    pub action: BreakerAction,
    pub trip_reason: TripReason,
    pub usage_bps: u32,
    pub deadline_bps: u32,
    pub xrun_risk: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerTransitionEvent {
    pub block_seq: u64,
    pub from: BreakerState,
    pub to: BreakerState,
    pub reason: TripReason,
    pub usage_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginQuotaSnapshot {
    pub plugin_id: String,
    pub tier: QuotaTier,
    pub state: BreakerState,
    pub last_action: BreakerAction,
    pub last_trip_reason: TripReason,
    pub smoothed_usage_bps: u32,
    pub peak_usage_bps: u32,
    pub consecutive_overruns: u32,
    pub consecutive_probe_ok: u32,
    pub cooldown_remaining: u32,
    pub total_blocks: u64,
    pub total_overruns: u64,
    pub total_trips: u64,
    pub total_xrun_risk_blocks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClusterQuotaSummary {
    pub cluster_budget_us: u64,
    pub estimated_load_us: u64,
    pub total_plugins: usize,
    pub closed_count: usize,
    pub warning_count: usize,
    pub open_count: usize,
    pub half_open_count: usize,
    pub isolated_count: usize,
    pub over_cluster_budget: bool,
}

pub fn compute_block_deadline_us(
    sample_rate_hz: u32,
    block_frames: u32,
) -> Result<u64, QuotaBreakerError> {
    if sample_rate_hz == 0 {
        return Err(QuotaBreakerError::InvalidSampleRate);
    }
    if block_frames == 0 {
        return Err(QuotaBreakerError::InvalidBlockFrames);
    }
    let numerator = u128::from(block_frames).saturating_mul(u128::from(MICROS_PER_SECOND));
    let deadline = numerator / u128::from(sample_rate_hz);
    Ok(deadline.min(u128::from(u64::MAX)) as u64)
}

pub fn compute_usage_bps(elapsed_us: u64, budget_us: u64) -> Result<u32, QuotaBreakerError> {
    if budget_us == 0 {
        return Err(QuotaBreakerError::InvalidBudgetUs);
    }
    let scaled = u128::from(elapsed_us).saturating_mul(u128::from(BPS_SCALE));
    let bps = scaled / u128::from(budget_us);
    Ok(bps.min(u128::from(u32::MAX)) as u32)
}

fn validate_plugin_id(plugin_id: &str) -> Result<(), QuotaBreakerError> {
    if plugin_id.trim().is_empty() {
        return Err(QuotaBreakerError::EmptyPluginId);
    }
    if plugin_id.len() > MAX_PLUGIN_ID_LEN {
        return Err(QuotaBreakerError::PluginIdTooLong);
    }
    Ok(())
}

fn smooth_ema_bps(prev_bps: u32, current_bps: u32, alpha_bps: u16, is_first: bool) -> u32 {
    if is_first {
        return current_bps;
    }
    let alpha = u64::from(alpha_bps);
    let inv = BPS_SCALE.saturating_sub(alpha);
    let blended = u64::from(current_bps)
        .saturating_mul(alpha)
        .saturating_add(u64::from(prev_bps).saturating_mul(inv));
    (blended / BPS_SCALE).min(u64::from(u32::MAX)) as u32
}

#[derive(Debug, Clone)]
pub struct PluginCpuQuotaBreaker {
    plugin_id: String,
    policy: CpuQuotaPolicy,
    state: BreakerState,
    last_action: BreakerAction,
    last_trip_reason: TripReason,
    last_block_seq: Option<u64>,
    smoothed_usage_bps: u32,
    peak_usage_bps: u32,
    consecutive_overruns: u32,
    consecutive_probe_ok: u32,
    cooldown_remaining: u32,
    total_blocks: u64,
    total_overruns: u64,
    total_trips: u64,
    total_xrun_risk_blocks: u64,
    audit_log: Vec<BreakerTransitionEvent>,
}

impl PluginCpuQuotaBreaker {
    pub fn new(
        plugin_id: impl Into<String>,
        policy: CpuQuotaPolicy,
    ) -> Result<Self, QuotaBreakerError> {
        let id = plugin_id.into();
        validate_plugin_id(&id)?;
        policy.validate()?;
        Ok(Self {
            plugin_id: id,
            policy,
            state: BreakerState::Closed,
            last_action: BreakerAction::Allow,
            last_trip_reason: TripReason::None,
            last_block_seq: None,
            smoothed_usage_bps: 0,
            peak_usage_bps: 0,
            consecutive_overruns: 0,
            consecutive_probe_ok: 0,
            cooldown_remaining: 0,
            total_blocks: 0,
            total_overruns: 0,
            total_trips: 0,
            total_xrun_risk_blocks: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn state(&self) -> BreakerState {
        self.state
    }

    pub fn policy(&self) -> &CpuQuotaPolicy {
        &self.policy
    }

    pub fn audit_log(&self) -> &[BreakerTransitionEvent] {
        &self.audit_log
    }

    pub fn observe_block(
        &mut self,
        sample: BlockUsageSample,
    ) -> Result<BreakerDecision, QuotaBreakerError> {
        if let Some(prev) = self.last_block_seq
            && sample.block_seq <= prev
        {
            return Err(QuotaBreakerError::NonMonotonicBlockSequence);
        }
        let deadline_us = compute_block_deadline_us(sample.sample_rate_hz, sample.block_frames)?;
        let usage_bps = compute_usage_bps(sample.elapsed_us, self.policy.budget_us_per_block)?;
        let deadline_bps = if deadline_us == 0 {
            u32::MAX
        } else {
            compute_usage_bps(sample.elapsed_us, deadline_us)?
        };
        let is_first = self.total_blocks == 0;
        let xrun_risk = deadline_bps >= BPS_SCALE as u32;

        self.last_block_seq = Some(sample.block_seq);
        self.total_blocks = self.total_blocks.saturating_add(1);
        self.smoothed_usage_bps = smooth_ema_bps(
            self.smoothed_usage_bps,
            usage_bps,
            self.policy.ema_alpha_bps,
            is_first,
        );
        if usage_bps > self.peak_usage_bps {
            self.peak_usage_bps = usage_bps;
        }
        if xrun_risk {
            self.total_xrun_risk_blocks = self.total_xrun_risk_blocks.saturating_add(1);
        }

        let immediate_fault = self.detect_immediate_fault(sample, usage_bps);
        let is_overrun = usage_bps >= u32::from(self.policy.trip_ratio_bps);
        if is_overrun {
            self.total_overruns = self.total_overruns.saturating_add(1);
            self.consecutive_overruns = self.consecutive_overruns.saturating_add(1);
        } else {
            self.consecutive_overruns = 0;
        }

        let from = self.state;
        let (next_state, action, reason) = match from {
            BreakerState::Isolated => (
                BreakerState::Isolated,
                BreakerAction::IsolatePlugin,
                self.last_trip_reason,
            ),
            BreakerState::Open => {
                if self.cooldown_remaining > 0 {
                    self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
                }
                if self.cooldown_remaining == 0 {
                    self.consecutive_probe_ok = 0;
                    (
                        BreakerState::HalfOpen,
                        BreakerAction::ProbeAllow,
                        self.last_trip_reason,
                    )
                } else {
                    (
                        BreakerState::Open,
                        BreakerAction::SafeBypass,
                        self.last_trip_reason,
                    )
                }
            }
            BreakerState::HalfOpen => {
                if let Some(fault) = immediate_fault {
                    self.enter_trip(fault, true)
                } else if is_overrun {
                    self.enter_trip(TripReason::ConsecutiveCpuOverrun, true)
                } else {
                    self.consecutive_probe_ok = self.consecutive_probe_ok.saturating_add(1);
                    if self.consecutive_probe_ok >= self.policy.probe_success_required {
                        self.consecutive_probe_ok = 0;
                        (BreakerState::Closed, BreakerAction::Allow, TripReason::None)
                    } else {
                        (
                            BreakerState::HalfOpen,
                            BreakerAction::ProbeAllow,
                            self.last_trip_reason,
                        )
                    }
                }
            }
            BreakerState::Closed | BreakerState::Warning => {
                if let Some(fault) = immediate_fault {
                    self.enter_trip(fault, false)
                } else if self.consecutive_overruns >= self.policy.max_consecutive_overruns {
                    self.enter_trip(TripReason::ConsecutiveCpuOverrun, false)
                } else if usage_bps >= u32::from(self.policy.warning_ratio_bps) {
                    (
                        BreakerState::Warning,
                        BreakerAction::WarnAndAllow,
                        TripReason::None,
                    )
                } else {
                    (BreakerState::Closed, BreakerAction::Allow, TripReason::None)
                }
            }
        };

        self.state = next_state;
        self.last_action = action;
        if reason != TripReason::None {
            self.last_trip_reason = reason;
        } else if next_state == BreakerState::Closed {
            self.last_trip_reason = TripReason::None;
        }

        if from != next_state {
            self.record_audit(BreakerTransitionEvent {
                block_seq: sample.block_seq,
                from,
                to: next_state,
                reason,
                usage_bps,
            });
        }

        Ok(BreakerDecision {
            state: next_state,
            action,
            trip_reason: self.last_trip_reason,
            usage_bps,
            deadline_bps,
            xrun_risk,
        })
    }

    pub fn force_trip(&mut self, reason: TripReason) -> Result<(), QuotaBreakerError> {
        if reason == TripReason::None {
            return Err(QuotaBreakerError::EmptyManualTripReason);
        }
        let from = self.state;
        let (next_state, action, trip_reason) = self.enter_trip(reason, false);
        self.state = next_state;
        self.last_action = action;
        self.last_trip_reason = trip_reason;
        let seq = match self.last_block_seq {
            Some(value) => value,
            None => 0,
        };
        if from != next_state {
            self.record_audit(BreakerTransitionEvent {
                block_seq: seq,
                from,
                to: next_state,
                reason: trip_reason,
                usage_bps: self.smoothed_usage_bps,
            });
        }
        Ok(())
    }

    pub fn manual_reset(&mut self) {
        let from = self.state;
        self.state = BreakerState::Closed;
        self.last_action = BreakerAction::Allow;
        self.last_trip_reason = TripReason::None;
        self.consecutive_overruns = 0;
        self.consecutive_probe_ok = 0;
        self.cooldown_remaining = 0;
        self.total_trips = 0;
        if from != BreakerState::Closed {
            let seq = match self.last_block_seq {
                Some(value) => value,
                None => 0,
            };
            self.record_audit(BreakerTransitionEvent {
                block_seq: seq,
                from,
                to: BreakerState::Closed,
                reason: TripReason::None,
                usage_bps: self.smoothed_usage_bps,
            });
        }
    }

    pub fn snapshot(&self) -> PluginQuotaSnapshot {
        PluginQuotaSnapshot {
            plugin_id: self.plugin_id.clone(),
            tier: self.policy.tier,
            state: self.state,
            last_action: self.last_action,
            last_trip_reason: self.last_trip_reason,
            smoothed_usage_bps: self.smoothed_usage_bps,
            peak_usage_bps: self.peak_usage_bps,
            consecutive_overruns: self.consecutive_overruns,
            consecutive_probe_ok: self.consecutive_probe_ok,
            cooldown_remaining: self.cooldown_remaining,
            total_blocks: self.total_blocks,
            total_overruns: self.total_overruns,
            total_trips: self.total_trips,
            total_xrun_risk_blocks: self.total_xrun_risk_blocks,
        }
    }

    pub fn estimated_cpu_us(&self) -> u64 {
        if self.state.is_bypassing() {
            return 0;
        }
        let raw = u128::from(self.policy.budget_us_per_block)
            .saturating_mul(u128::from(self.smoothed_usage_bps));
        (raw / u128::from(BPS_SCALE)).min(u128::from(u64::MAX)) as u64
    }

    fn detect_immediate_fault(
        &self,
        sample: BlockUsageSample,
        usage_bps: u32,
    ) -> Option<TripReason> {
        if sample.non_finite_outputs > self.policy.max_non_finite_outputs_per_block {
            return Some(TripReason::NonFiniteOutputStorm);
        }
        if sample.heap_alloc_bytes > self.policy.max_heap_alloc_bytes_per_block {
            return Some(TripReason::RealtimeHeapAllocation);
        }
        if sample.param_events > self.policy.max_param_events_per_block {
            return Some(TripReason::ParamEventFlood);
        }
        if usage_bps >= u32::from(self.policy.hard_abort_ratio_bps) {
            return Some(TripReason::HardCpuSpike);
        }
        None
    }

    fn enter_trip(
        &mut self,
        reason: TripReason,
        from_probe: bool,
    ) -> (BreakerState, BreakerAction, TripReason) {
        self.total_trips = self.total_trips.saturating_add(1);
        self.consecutive_probe_ok = 0;
        let should_isolate =
            from_probe || self.total_trips >= u64::from(self.policy.max_open_trips_before_isolate);
        if should_isolate {
            self.cooldown_remaining = 0;
            (BreakerState::Isolated, BreakerAction::IsolatePlugin, reason)
        } else {
            self.cooldown_remaining = self.policy.cooldown_blocks;
            (BreakerState::Open, BreakerAction::SafeBypass, reason)
        }
    }

    fn record_audit(&mut self, event: BreakerTransitionEvent) {
        if self.audit_log.len() >= MAX_AUDIT_EVENTS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(event);
    }
}

#[derive(Debug, Clone)]
pub struct BreakerClusterRegistry {
    cluster_budget_us: u64,
    breakers: BTreeMap<String, PluginCpuQuotaBreaker>,
}

impl BreakerClusterRegistry {
    pub fn new(cluster_budget_us: u64) -> Result<Self, QuotaBreakerError> {
        if cluster_budget_us == 0 {
            return Err(QuotaBreakerError::InvalidClusterBudget);
        }
        Ok(Self {
            cluster_budget_us,
            breakers: BTreeMap::new(),
        })
    }

    pub fn register(
        &mut self,
        plugin_id: impl Into<String>,
        policy: CpuQuotaPolicy,
    ) -> Result<(), QuotaBreakerError> {
        let id = plugin_id.into();
        if self.breakers.contains_key(&id) {
            return Err(QuotaBreakerError::DuplicatePluginId);
        }
        let breaker = PluginCpuQuotaBreaker::new(id.clone(), policy)?;
        self.breakers.insert(id, breaker);
        Ok(())
    }

    pub fn remove(&mut self, plugin_id: &str) -> bool {
        self.breakers.remove(plugin_id).is_some()
    }

    pub fn get(&self, plugin_id: &str) -> Option<&PluginCpuQuotaBreaker> {
        self.breakers.get(plugin_id)
    }

    pub fn record_block(
        &mut self,
        plugin_id: &str,
        sample: BlockUsageSample,
    ) -> Result<BreakerDecision, QuotaBreakerError> {
        let breaker = self
            .breakers
            .get_mut(plugin_id)
            .ok_or(QuotaBreakerError::PluginNotFound)?;
        breaker.observe_block(sample)
    }

    pub fn cluster_summary(&self) -> ClusterQuotaSummary {
        let mut estimated_load_us = 0u64;
        let mut closed_count = 0usize;
        let mut warning_count = 0usize;
        let mut open_count = 0usize;
        let mut half_open_count = 0usize;
        let mut isolated_count = 0usize;

        for breaker in self.breakers.values() {
            estimated_load_us = estimated_load_us.saturating_add(breaker.estimated_cpu_us());
            match breaker.state() {
                BreakerState::Closed => closed_count += 1,
                BreakerState::Warning => warning_count += 1,
                BreakerState::Open => open_count += 1,
                BreakerState::HalfOpen => half_open_count += 1,
                BreakerState::Isolated => isolated_count += 1,
            }
        }

        ClusterQuotaSummary {
            cluster_budget_us: self.cluster_budget_us,
            estimated_load_us,
            total_plugins: self.breakers.len(),
            closed_count,
            warning_count,
            open_count,
            half_open_count,
            isolated_count,
            over_cluster_budget: estimated_load_us > self.cluster_budget_us,
        }
    }

    pub fn shed_candidates(&self) -> Vec<String> {
        let mut ranked: Vec<(u8, std::cmp::Reverse<u32>, &str)> = self
            .breakers
            .iter()
            .filter(|(_, b)| matches!(b.state(), BreakerState::Warning | BreakerState::Closed))
            .map(|(id, b)| {
                let priority = match b.state() {
                    BreakerState::Warning => 0u8,
                    BreakerState::Closed => 1u8,
                    _ => 2u8,
                };
                (
                    priority,
                    std::cmp::Reverse(b.smoothed_usage_bps),
                    id.as_str(),
                )
            })
            .collect();
        ranked.sort_unstable();
        ranked.into_iter().map(|(_, _, id)| id.to_owned()).collect()
    }
}

pub fn encode_snapshot_canonical(snapshot: &PluginQuotaSnapshot) -> String {
    format!(
        "plugin_id={}\ntier={}\nstate={}\naction={}\nreason={}\nsmoothed_bps={}\npeak_bps={}\nconsec_over={}\nconsec_probe_ok={}\ncooldown={}\ntotal_blocks={}\ntotal_overruns={}\ntotal_trips={}\ntotal_xrun_risk={}\n",
        snapshot.plugin_id,
        snapshot.tier.label_zh(),
        snapshot.state.label_zh(),
        snapshot.last_action.label_zh(),
        snapshot.last_trip_reason.label_zh(),
        snapshot.smoothed_usage_bps,
        snapshot.peak_usage_bps,
        snapshot.consecutive_overruns,
        snapshot.consecutive_probe_ok,
        snapshot.cooldown_remaining,
        snapshot.total_blocks,
        snapshot.total_overruns,
        snapshot.total_trips,
        snapshot.total_xrun_risk_blocks,
    )
}

pub fn compute_snapshot_fnv1a64(snapshot: &PluginQuotaSnapshot) -> u64 {
    let encoded = encode_snapshot_canonical(snapshot);
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in encoded.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}
