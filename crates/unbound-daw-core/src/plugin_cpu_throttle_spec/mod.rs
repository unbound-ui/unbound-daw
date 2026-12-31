use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const DEFAULT_WINDOW_CAPACITY: usize = 64;
pub const MAX_WINDOW_CAPACITY: usize = 256;
pub const MAX_TRACKED_PLUGINS: usize = 128;
pub const PER_MILLION_SCALE: u32 = 1_000_000;
pub const PER_THOUSAND_SCALE: u32 = 1_000;
pub const MAX_PLUGIN_ID_LEN: usize = 96;
pub const MIN_BLOCK_BUDGET_NS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleError {
    InvalidWindowCapacity,
    InvalidBudget,
    InvalidThresholdOrder,
    InvalidConsecutiveCount,
    InvalidPluginId,
    InvalidPriorityWeight,
    InvalidElapsedTime,
    PluginCapacityExceeded,
    PluginAlreadyRegistered,
    PluginNotFound,
    InvalidAudioBlockSpec,
    InvalidTotalBudgetShare,
    ExemptCapacityExceeded,
}

impl ThrottleError {
    pub const fn message(&self) -> &'static str {
        match self {
            Self::InvalidWindowCapacity => "滑动窗口容量必须在有效范围内",
            Self::InvalidBudget => "音频块时间预算必须大于等于最小阈值",
            Self::InvalidThresholdOrder => {
                "阈值顺序无效：恢复阈值必须低于软降级阈值，且软降级阈值不得高于静音与旁通阈值"
            }
            Self::InvalidConsecutiveCount => "连续超限与恢复计数阈值必须大于零",
            Self::InvalidPluginId => "插件标识不能为空且不得超出长度上限或包含控制字符",
            Self::InvalidPriorityWeight => "插件优先级权重必须大于零",
            Self::InvalidElapsedTime => "插件单块处理耗时无效",
            Self::PluginCapacityExceeded => "已登记插件数量达到上限",
            Self::PluginAlreadyRegistered => "插件标识已存在，禁止重复登记",
            Self::PluginNotFound => "未找到指定插件",
            Self::InvalidAudioBlockSpec => "采样率与音频块帧数必须大于零",
            Self::InvalidTotalBudgetShare => "总预算比例上限必须在有效区间内",
            Self::ExemptCapacityExceeded => "豁免自动旁通的插件数量超过上限",
        }
    }
}

impl fmt::Display for ThrottleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl Error for ThrottleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThrottleState {
    Normal,
    SoftDegraded,
    Muted,
    Bypassed,
}

impl ThrottleState {
    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::Normal => "正常运行",
            Self::SoftDegraded => "软降级",
            Self::Muted => "静音保护",
            Self::Bypassed => "自动旁通",
        }
    }

    pub const fn is_throttled(&self) -> bool {
        !matches!(self, Self::Normal)
    }

    pub const fn is_bypassed(&self) -> bool {
        matches!(self, Self::Bypassed)
    }

    pub const fn step_down(&self) -> Self {
        match self {
            Self::Bypassed => Self::Muted,
            Self::Muted => Self::SoftDegraded,
            Self::SoftDegraded | Self::Normal => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginPriority {
    MasterCritical,
    RealtimeEssential,
    StandardMix,
    BackgroundAuxiliary,
}

impl PluginPriority {
    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::MasterCritical => "母带关键",
            Self::RealtimeEssential => "实时核心",
            Self::StandardMix => "常规混音",
            Self::BackgroundAuxiliary => "后台辅助",
        }
    }

    pub const fn default_weight(&self) -> u32 {
        match self {
            Self::MasterCritical => 40,
            Self::RealtimeEssential => 25,
            Self::StandardMix => 15,
            Self::BackgroundAuxiliary => 10,
        }
    }

    pub const fn is_default_exempt(&self) -> bool {
        matches!(self, Self::MasterCritical)
    }

    pub const fn pressure_rank(&self) -> u8 {
        match self {
            Self::BackgroundAuxiliary => 0,
            Self::StandardMix => 1,
            Self::RealtimeEssential => 2,
            Self::MasterCritical => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExemptionPolicy {
    pub allow_soft_degrade_when_exempt: bool,
    pub allow_mute_when_exempt: bool,
    pub allow_bypass_when_exempt: bool,
    pub max_exempt_plugins: usize,
}

impl Default for ExemptionPolicy {
    fn default() -> Self {
        Self {
            allow_soft_degrade_when_exempt: true,
            allow_mute_when_exempt: false,
            allow_bypass_when_exempt: false,
            max_exempt_plugins: 8,
        }
    }
}

impl ExemptionPolicy {
    pub const fn clamp_state(
        &self,
        candidate: ThrottleState,
        is_exempt: bool,
    ) -> (ThrottleState, bool) {
        if !is_exempt {
            return (candidate, false);
        }
        match candidate {
            ThrottleState::Normal => (ThrottleState::Normal, false),
            ThrottleState::SoftDegraded => {
                if self.allow_soft_degrade_when_exempt {
                    (ThrottleState::SoftDegraded, false)
                } else {
                    (ThrottleState::Normal, true)
                }
            }
            ThrottleState::Muted => {
                if self.allow_mute_when_exempt {
                    (ThrottleState::Muted, false)
                } else if self.allow_soft_degrade_when_exempt {
                    (ThrottleState::SoftDegraded, true)
                } else {
                    (ThrottleState::Normal, true)
                }
            }
            ThrottleState::Bypassed => {
                if self.allow_bypass_when_exempt {
                    (ThrottleState::Bypassed, false)
                } else if self.allow_mute_when_exempt {
                    (ThrottleState::Muted, true)
                } else if self.allow_soft_degrade_when_exempt {
                    (ThrottleState::SoftDegraded, true)
                } else {
                    (ThrottleState::Normal, true)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThrottleConfig {
    pub window_capacity: usize,
    pub soft_degrade_ratio_ppm: u32,
    pub mute_ratio_ppm: u32,
    pub bypass_ratio_ppm: u32,
    pub recover_ratio_ppm: u32,
    pub soft_degrade_streak: u32,
    pub mute_streak: u32,
    pub bypass_streak: u32,
    pub recover_streak: u32,
    pub recover_cooldown_blocks: u32,
    pub max_total_budget_share_ppm: u32,
    pub exemption: ExemptionPolicy,
}

impl ThrottleConfig {
    pub const fn commercial_default() -> Self {
        Self {
            window_capacity: DEFAULT_WINDOW_CAPACITY,
            soft_degrade_ratio_ppm: 750_000,
            mute_ratio_ppm: 1_000_000,
            bypass_ratio_ppm: 1_250_000,
            recover_ratio_ppm: 600_000,
            soft_degrade_streak: 3,
            mute_streak: 2,
            bypass_streak: 2,
            recover_streak: 4,
            recover_cooldown_blocks: 2,
            max_total_budget_share_ppm: 850_000,
            exemption: ExemptionPolicy {
                allow_soft_degrade_when_exempt: true,
                allow_mute_when_exempt: false,
                allow_bypass_when_exempt: false,
                max_exempt_plugins: 8,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ThrottleError> {
        if self.window_capacity == 0 || self.window_capacity > MAX_WINDOW_CAPACITY {
            return Err(ThrottleError::InvalidWindowCapacity);
        }
        if self.recover_ratio_ppm == 0
            || self.recover_ratio_ppm >= self.soft_degrade_ratio_ppm
            || self.soft_degrade_ratio_ppm > self.mute_ratio_ppm
            || self.mute_ratio_ppm > self.bypass_ratio_ppm
        {
            return Err(ThrottleError::InvalidThresholdOrder);
        }
        if self.soft_degrade_streak == 0
            || self.mute_streak == 0
            || self.bypass_streak == 0
            || self.recover_streak == 0
        {
            return Err(ThrottleError::InvalidConsecutiveCount);
        }
        if self.max_total_budget_share_ppm == 0
            || self.max_total_budget_share_ppm > PER_MILLION_SCALE
        {
            return Err(ThrottleError::InvalidTotalBudgetShare);
        }
        Ok(())
    }
}

impl Default for ThrottleConfig {
    fn default() -> Self {
        Self::commercial_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBlockSpec {
    pub sample_rate_hz: u32,
    pub block_frames: u32,
}

impl AudioBlockSpec {
    pub const fn new(sample_rate_hz: u32, block_frames: u32) -> Self {
        Self {
            sample_rate_hz,
            block_frames,
        }
    }

    pub fn budget_ns(&self) -> Result<u64, ThrottleError> {
        if self.sample_rate_hz == 0 || self.block_frames == 0 {
            return Err(ThrottleError::InvalidAudioBlockSpec);
        }
        let numerator = u128::from(self.block_frames).saturating_mul(1_000_000_000);
        let budget = numerator / u128::from(self.sample_rate_hz);
        let budget_u64 = u64::try_from(budget).unwrap_or(u64::MAX);
        if budget_u64 < MIN_BLOCK_BUDGET_NS {
            return Err(ThrottleError::InvalidBudget);
        }
        Ok(budget_u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowStatsSnapshot {
    pub sample_count: usize,
    pub mean_ns: u64,
    pub peak_ns: u64,
    pub min_ns: u64,
    pub p95_ns: u64,
    pub p99_ns: u64,
    pub latest_ns: u64,
    pub mean_ratio_ppm: u32,
    pub peak_ratio_ppm: u32,
    pub p95_ratio_ppm: u32,
}

#[derive(Debug, Clone)]
pub struct SlidingWindowStats {
    samples: Vec<u64>,
    head: usize,
    count: usize,
    sum_ns: u128,
    peak_ns: u64,
    total_recorded: u64,
}

impl SlidingWindowStats {
    pub fn new(capacity: usize) -> Result<Self, ThrottleError> {
        if capacity == 0 || capacity > MAX_WINDOW_CAPACITY {
            return Err(ThrottleError::InvalidWindowCapacity);
        }
        Ok(Self {
            samples: vec![0; capacity],
            head: 0,
            count: 0,
            sum_ns: 0,
            peak_ns: 0,
            total_recorded: 0,
        })
    }

    pub fn record(&mut self, elapsed_ns: u64) {
        let cap = self.samples.len();
        if self.count == cap {
            let evicted = self.samples[self.head];
            self.sum_ns = self.sum_ns.saturating_sub(u128::from(evicted));
            self.samples[self.head] = elapsed_ns;
            if evicted == self.peak_ns && elapsed_ns < evicted {
                self.recompute_peak();
            } else if elapsed_ns > self.peak_ns {
                self.peak_ns = elapsed_ns;
            }
        } else {
            self.samples[self.head] = elapsed_ns;
            self.count += 1;
            if elapsed_ns > self.peak_ns {
                self.peak_ns = elapsed_ns;
            }
        }
        self.sum_ns = self.sum_ns.saturating_add(u128::from(elapsed_ns));
        self.head = (self.head + 1) % cap;
        self.total_recorded = self.total_recorded.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.samples.fill(0);
        self.head = 0;
        self.count = 0;
        self.sum_ns = 0;
        self.peak_ns = 0;
    }

    pub fn count(&self) -> usize {
        self.count
    }

    pub fn capacity(&self) -> usize {
        self.samples.len()
    }

    pub fn total_recorded(&self) -> u64 {
        self.total_recorded
    }

    pub fn mean_ns(&self) -> u64 {
        if self.count == 0 {
            return 0;
        }
        u64::try_from(self.sum_ns / (self.count as u128)).unwrap_or(u64::MAX)
    }

    pub fn peak_ns(&self) -> u64 {
        self.peak_ns
    }

    pub fn min_ns(&self) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let mut best = u64::MAX;
        for sample in self.active_samples() {
            if sample < best {
                best = sample;
            }
        }
        best
    }

    pub fn latest_ns(&self) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let cap = self.samples.len();
        let idx = (self.head + cap - 1) % cap;
        self.samples[idx]
    }

    pub fn percentile_ns(&self, permille: u32) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let clamped = permille.min(PER_THOUSAND_SCALE);
        let mut sorted = self.active_samples();
        sorted.sort_unstable();
        if clamped == 0 {
            return sorted[0];
        }
        let scaled = u128::from(sorted.len() as u64).saturating_mul(u128::from(clamped));
        let rank = scaled.div_ceil(u128::from(PER_THOUSAND_SCALE));
        let idx = usize::try_from(rank.saturating_sub(1))
            .unwrap_or(sorted.len().saturating_sub(1))
            .min(sorted.len().saturating_sub(1));
        sorted[idx]
    }

    pub fn snapshot(&self, budget_ns: u64) -> WindowStatsSnapshot {
        let mean_ns = self.mean_ns();
        let peak_ns = self.peak_ns();
        let p95_ns = self.percentile_ns(950);
        let p99_ns = self.percentile_ns(990);
        WindowStatsSnapshot {
            sample_count: self.count,
            mean_ns,
            peak_ns,
            min_ns: self.min_ns(),
            p95_ns,
            p99_ns,
            latest_ns: self.latest_ns(),
            mean_ratio_ppm: compute_ratio_ppm(mean_ns, budget_ns),
            peak_ratio_ppm: compute_ratio_ppm(peak_ns, budget_ns),
            p95_ratio_ppm: compute_ratio_ppm(p95_ns, budget_ns),
        }
    }

    fn active_samples(&self) -> Vec<u64> {
        let cap = self.samples.len();
        if self.count < cap {
            return self.samples[..self.count].to_vec();
        }
        let mut out = Vec::with_capacity(cap);
        out.extend_from_slice(&self.samples[self.head..cap]);
        out.extend_from_slice(&self.samples[..self.head]);
        out
    }

    fn recompute_peak(&mut self) {
        let mut best = 0;
        for sample in self.active_samples() {
            if sample > best {
                best = sample;
            }
        }
        self.peak_ns = best;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionReason {
    ConsecutiveSoftOverrun,
    ConsecutiveMuteOverrun,
    ConsecutiveBypassOverrun,
    HysteresisRecovered,
    ExemptFromBypass,
    ManualReset,
    GlobalBudgetPressure,
}

impl TransitionReason {
    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::ConsecutiveSoftOverrun => "连续轻度超限触发软降级",
            Self::ConsecutiveMuteOverrun => "连续重度超限触发静音保护",
            Self::ConsecutiveBypassOverrun => "连续严重过载触发自动旁通",
            Self::HysteresisRecovered => "耗时持续低于恢复阈值，滞回降级恢复",
            Self::ExemptFromBypass => "受豁免策略保护，阻止自动旁通",
            Self::ManualReset => "手动重置保护状态",
            Self::GlobalBudgetPressure => "全局音频块预算超限触发优先级节流",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleTransition {
    pub plugin_id: String,
    pub from: ThrottleState,
    pub to: ThrottleState,
    pub reason: TransitionReason,
    pub observed_ratio_ppm: u32,
    pub streak: u32,
}

#[derive(Debug, Clone)]
pub struct PluginThrottleUnit {
    plugin_id: String,
    priority: PluginPriority,
    weight: u32,
    explicit_exempt: bool,
    allocated_budget_ns: u64,
    window: SlidingWindowStats,
    state: ThrottleState,
    soft_streak: u32,
    mute_streak: u32,
    bypass_streak: u32,
    recover_streak: u32,
    blocks_in_state: u32,
    total_transitions: u64,
    exemption_blocks: u64,
}

impl PluginThrottleUnit {
    pub fn new(
        plugin_id: String,
        priority: PluginPriority,
        weight: u32,
        explicit_exempt: bool,
        allocated_budget_ns: u64,
        window_capacity: usize,
    ) -> Result<Self, ThrottleError> {
        validate_plugin_id(&plugin_id)?;
        if weight == 0 {
            return Err(ThrottleError::InvalidPriorityWeight);
        }
        if allocated_budget_ns < MIN_BLOCK_BUDGET_NS {
            return Err(ThrottleError::InvalidBudget);
        }
        Ok(Self {
            plugin_id,
            priority,
            weight,
            explicit_exempt,
            allocated_budget_ns,
            window: SlidingWindowStats::new(window_capacity)?,
            state: ThrottleState::Normal,
            soft_streak: 0,
            mute_streak: 0,
            bypass_streak: 0,
            recover_streak: 0,
            blocks_in_state: 0,
            total_transitions: 0,
            exemption_blocks: 0,
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn priority(&self) -> PluginPriority {
        self.priority
    }

    pub fn weight(&self) -> u32 {
        self.weight
    }

    pub fn is_exempt(&self) -> bool {
        self.explicit_exempt || self.priority.is_default_exempt()
    }

    pub fn allocated_budget_ns(&self) -> u64 {
        self.allocated_budget_ns
    }

    pub fn set_allocated_budget_ns(&mut self, budget_ns: u64) -> Result<(), ThrottleError> {
        if budget_ns < MIN_BLOCK_BUDGET_NS {
            return Err(ThrottleError::InvalidBudget);
        }
        self.allocated_budget_ns = budget_ns;
        Ok(())
    }

    pub fn state(&self) -> ThrottleState {
        self.state
    }

    pub fn total_transitions(&self) -> u64 {
        self.total_transitions
    }

    pub fn exemption_blocks(&self) -> u64 {
        self.exemption_blocks
    }

    pub fn snapshot(&self) -> WindowStatsSnapshot {
        self.window.snapshot(self.allocated_budget_ns)
    }

    pub fn observe_block(
        &mut self,
        elapsed_ns: u64,
        cfg: &ThrottleConfig,
    ) -> Option<ThrottleTransition> {
        self.window.record(elapsed_ns);
        self.blocks_in_state = self.blocks_in_state.saturating_add(1);
        let ratio_ppm = compute_ratio_ppm(elapsed_ns, self.allocated_budget_ns);

        if ratio_ppm >= cfg.bypass_ratio_ppm {
            self.bypass_streak = self.bypass_streak.saturating_add(1);
            self.mute_streak = self.mute_streak.saturating_add(1);
            self.soft_streak = self.soft_streak.saturating_add(1);
            self.recover_streak = 0;
        } else if ratio_ppm >= cfg.mute_ratio_ppm {
            self.bypass_streak = 0;
            self.mute_streak = self.mute_streak.saturating_add(1);
            self.soft_streak = self.soft_streak.saturating_add(1);
            self.recover_streak = 0;
        } else if ratio_ppm >= cfg.soft_degrade_ratio_ppm {
            self.bypass_streak = 0;
            self.mute_streak = 0;
            self.soft_streak = self.soft_streak.saturating_add(1);
            self.recover_streak = 0;
        } else if ratio_ppm <= cfg.recover_ratio_ppm {
            self.bypass_streak = 0;
            self.mute_streak = 0;
            self.soft_streak = 0;
            self.recover_streak = self.recover_streak.saturating_add(1);
        } else {
            self.bypass_streak = 0;
            self.mute_streak = 0;
            self.soft_streak = 0;
            self.recover_streak = 0;
        }

        let desired = if self.bypass_streak >= cfg.bypass_streak {
            Some((
                ThrottleState::Bypassed,
                TransitionReason::ConsecutiveBypassOverrun,
                self.bypass_streak,
            ))
        } else if self.mute_streak >= cfg.mute_streak {
            Some((
                ThrottleState::Muted,
                TransitionReason::ConsecutiveMuteOverrun,
                self.mute_streak,
            ))
        } else if self.soft_streak >= cfg.soft_degrade_streak {
            Some((
                ThrottleState::SoftDegraded,
                TransitionReason::ConsecutiveSoftOverrun,
                self.soft_streak,
            ))
        } else {
            None
        };

        if let Some((candidate, base_reason, streak)) = desired {
            let (effective, clamped_by_exempt) =
                cfg.exemption.clamp_state(candidate, self.is_exempt());
            if clamped_by_exempt {
                self.exemption_blocks = self.exemption_blocks.saturating_add(1);
            }
            if effective > self.state {
                let reason = if clamped_by_exempt {
                    TransitionReason::ExemptFromBypass
                } else {
                    base_reason
                };
                return Some(self.apply_transition(effective, reason, ratio_ppm, streak));
            }
            return None;
        }

        if self.state != ThrottleState::Normal
            && self.recover_streak >= cfg.recover_streak
            && self.blocks_in_state >= cfg.recover_cooldown_blocks
        {
            let next_state = self.state.step_down();
            let streak = self.recover_streak;
            self.recover_streak = 0;
            return Some(self.apply_transition(
                next_state,
                TransitionReason::HysteresisRecovered,
                ratio_ppm,
                streak,
            ));
        }

        None
    }

    pub fn apply_global_pressure(
        &mut self,
        cfg: &ThrottleConfig,
        observed_ratio_ppm: u32,
    ) -> Option<ThrottleTransition> {
        let candidate = match self.state {
            ThrottleState::Normal => ThrottleState::SoftDegraded,
            ThrottleState::SoftDegraded => ThrottleState::Muted,
            ThrottleState::Muted => ThrottleState::Bypassed,
            ThrottleState::Bypassed => return None,
        };
        let (effective, clamped_by_exempt) = cfg.exemption.clamp_state(candidate, self.is_exempt());
        if clamped_by_exempt {
            self.exemption_blocks = self.exemption_blocks.saturating_add(1);
        }
        if effective <= self.state {
            return None;
        }
        let reason = if clamped_by_exempt {
            TransitionReason::ExemptFromBypass
        } else {
            TransitionReason::GlobalBudgetPressure
        };
        Some(self.apply_transition(effective, reason, observed_ratio_ppm, 1))
    }

    pub fn manual_reset(&mut self) -> Option<ThrottleTransition> {
        let from = self.state;
        self.soft_streak = 0;
        self.mute_streak = 0;
        self.bypass_streak = 0;
        self.recover_streak = 0;
        self.blocks_in_state = 0;
        self.window.reset();
        if from == ThrottleState::Normal {
            return None;
        }
        self.state = ThrottleState::Normal;
        self.total_transitions = self.total_transitions.saturating_add(1);
        Some(ThrottleTransition {
            plugin_id: self.plugin_id.clone(),
            from,
            to: ThrottleState::Normal,
            reason: TransitionReason::ManualReset,
            observed_ratio_ppm: 0,
            streak: 0,
        })
    }

    fn apply_transition(
        &mut self,
        to: ThrottleState,
        reason: TransitionReason,
        observed_ratio_ppm: u32,
        streak: u32,
    ) -> ThrottleTransition {
        let from = self.state;
        self.state = to;
        self.blocks_in_state = 0;
        self.total_transitions = self.total_transitions.saturating_add(1);
        ThrottleTransition {
            plugin_id: self.plugin_id.clone(),
            from,
            to,
            reason,
            observed_ratio_ppm,
            streak,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoordinatorSummary {
    pub total_plugins: usize,
    pub normal_count: usize,
    pub soft_degraded_count: usize,
    pub muted_count: usize,
    pub bypassed_count: usize,
    pub exempt_count: usize,
    pub usable_budget_ns: u64,
    pub allocated_budget_ns: u64,
}

#[derive(Debug, Clone)]
pub struct ThrottleCoordinator {
    config: ThrottleConfig,
    total_block_budget_ns: u64,
    plugins: BTreeMap<String, PluginThrottleUnit>,
}

impl ThrottleCoordinator {
    pub fn new(config: ThrottleConfig, total_block_budget_ns: u64) -> Result<Self, ThrottleError> {
        config.validate()?;
        if total_block_budget_ns < MIN_BLOCK_BUDGET_NS {
            return Err(ThrottleError::InvalidBudget);
        }
        Ok(Self {
            config,
            total_block_budget_ns,
            plugins: BTreeMap::new(),
        })
    }

    pub fn for_audio_block(
        config: ThrottleConfig,
        spec: AudioBlockSpec,
    ) -> Result<Self, ThrottleError> {
        let budget_ns = spec.budget_ns()?;
        Self::new(config, budget_ns)
    }

    pub fn config(&self) -> &ThrottleConfig {
        &self.config
    }

    pub fn total_block_budget_ns(&self) -> u64 {
        self.total_block_budget_ns
    }

    pub fn usable_budget_ns(&self) -> u64 {
        let scaled = u128::from(self.total_block_budget_ns)
            .saturating_mul(u128::from(self.config.max_total_budget_share_ppm));
        let budget = scaled / u128::from(PER_MILLION_SCALE);
        u64::try_from(budget).unwrap_or(u64::MAX)
    }

    pub fn register_plugin(
        &mut self,
        plugin_id: &str,
        priority: PluginPriority,
        weight: u32,
        explicit_exempt: bool,
    ) -> Result<(), ThrottleError> {
        validate_plugin_id(plugin_id)?;
        if weight == 0 {
            return Err(ThrottleError::InvalidPriorityWeight);
        }
        if self.plugins.len() >= MAX_TRACKED_PLUGINS {
            return Err(ThrottleError::PluginCapacityExceeded);
        }
        if self.plugins.contains_key(plugin_id) {
            return Err(ThrottleError::PluginAlreadyRegistered);
        }
        let will_be_exempt = explicit_exempt || priority.is_default_exempt();
        if will_be_exempt {
            let current_exempt = self
                .plugins
                .values()
                .filter(|unit| unit.is_exempt())
                .count();
            if current_exempt >= self.config.exemption.max_exempt_plugins {
                return Err(ThrottleError::ExemptCapacityExceeded);
            }
        }
        let initial_budget = self.usable_budget_ns().max(MIN_BLOCK_BUDGET_NS);
        let unit = PluginThrottleUnit::new(
            plugin_id.to_owned(),
            priority,
            weight,
            explicit_exempt,
            initial_budget,
            self.config.window_capacity,
        )?;
        self.plugins.insert(plugin_id.to_owned(), unit);
        self.rebalance_budgets();
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: &str) -> Result<(), ThrottleError> {
        if self.plugins.remove(plugin_id).is_none() {
            return Err(ThrottleError::PluginNotFound);
        }
        self.rebalance_budgets();
        Ok(())
    }

    pub fn rebalance_budgets(&mut self) -> u64 {
        if self.plugins.is_empty() {
            return 0;
        }
        let pool = self.usable_budget_ns();
        let total_weight: u128 = self
            .plugins
            .values()
            .map(|unit| u128::from(unit.weight))
            .sum();
        if total_weight == 0 {
            return 0;
        }

        let mut assigned_sum = 0_u64;
        let mut order: Vec<(u8, String)> = self
            .plugins
            .values()
            .map(|unit| {
                (
                    u8::MAX - unit.priority.pressure_rank(),
                    unit.plugin_id.clone(),
                )
            })
            .collect();
        order.sort();

        for unit in self.plugins.values_mut() {
            let share = u128::from(pool).saturating_mul(u128::from(unit.weight)) / total_weight;
            let budget = u64::try_from(share)
                .unwrap_or(u64::MAX)
                .max(MIN_BLOCK_BUDGET_NS);
            unit.allocated_budget_ns = budget;
            assigned_sum = assigned_sum.saturating_add(budget);
        }

        if pool > assigned_sum {
            let mut remainder = pool - assigned_sum;
            for (_, id) in &order {
                if remainder == 0 {
                    break;
                }
                if let Some(unit) = self.plugins.get_mut(id) {
                    unit.allocated_budget_ns = unit.allocated_budget_ns.saturating_add(1);
                    assigned_sum = assigned_sum.saturating_add(1);
                    remainder -= 1;
                }
            }
        }

        assigned_sum
    }

    pub fn record_plugin_block(
        &mut self,
        plugin_id: &str,
        elapsed_ns: u64,
    ) -> Result<Option<ThrottleTransition>, ThrottleError> {
        let unit = self
            .plugins
            .get_mut(plugin_id)
            .ok_or(ThrottleError::PluginNotFound)?;
        Ok(unit.observe_block(elapsed_ns, &self.config))
    }

    pub fn enforce_global_budget(&mut self, total_elapsed_ns: u64) -> Vec<ThrottleTransition> {
        let usable = self.usable_budget_ns();
        if total_elapsed_ns <= usable {
            return Vec::new();
        }
        let ratio_ppm = compute_ratio_ppm(total_elapsed_ns, usable);
        let mut candidates: Vec<(u8, u64, String)> = self
            .plugins
            .values()
            .filter(|unit| unit.state != ThrottleState::Bypassed)
            .map(|unit| {
                (
                    unit.priority.pressure_rank(),
                    u64::MAX - unit.window.latest_ns(),
                    unit.plugin_id.clone(),
                )
            })
            .collect();
        candidates.sort();

        let mut transitions = Vec::new();
        for (_, _, id) in candidates {
            if let Some(unit) = self.plugins.get_mut(&id)
                && let Some(transition) = unit.apply_global_pressure(&self.config, ratio_ppm)
            {
                transitions.push(transition);
                break;
            }
        }
        transitions
    }

    pub fn plugin_state(&self, plugin_id: &str) -> Result<ThrottleState, ThrottleError> {
        self.plugins
            .get(plugin_id)
            .map(PluginThrottleUnit::state)
            .ok_or(ThrottleError::PluginNotFound)
    }

    pub fn plugin_budget_ns(&self, plugin_id: &str) -> Result<u64, ThrottleError> {
        self.plugins
            .get(plugin_id)
            .map(PluginThrottleUnit::allocated_budget_ns)
            .ok_or(ThrottleError::PluginNotFound)
    }

    pub fn plugin_snapshot(&self, plugin_id: &str) -> Result<WindowStatsSnapshot, ThrottleError> {
        self.plugins
            .get(plugin_id)
            .map(PluginThrottleUnit::snapshot)
            .ok_or(ThrottleError::PluginNotFound)
    }

    pub fn reset_plugin(
        &mut self,
        plugin_id: &str,
    ) -> Result<Option<ThrottleTransition>, ThrottleError> {
        let unit = self
            .plugins
            .get_mut(plugin_id)
            .ok_or(ThrottleError::PluginNotFound)?;
        Ok(unit.manual_reset())
    }

    pub fn summary(&self) -> CoordinatorSummary {
        let mut normal_count = 0;
        let mut soft_degraded_count = 0;
        let mut muted_count = 0;
        let mut bypassed_count = 0;
        let mut exempt_count = 0;
        let mut allocated_budget_ns = 0_u64;

        for unit in self.plugins.values() {
            match unit.state {
                ThrottleState::Normal => normal_count += 1,
                ThrottleState::SoftDegraded => soft_degraded_count += 1,
                ThrottleState::Muted => muted_count += 1,
                ThrottleState::Bypassed => bypassed_count += 1,
            }
            if unit.is_exempt() {
                exempt_count += 1;
            }
            allocated_budget_ns = allocated_budget_ns.saturating_add(unit.allocated_budget_ns);
        }

        CoordinatorSummary {
            total_plugins: self.plugins.len(),
            normal_count,
            soft_degraded_count,
            muted_count,
            bypassed_count,
            exempt_count,
            usable_budget_ns: self.usable_budget_ns(),
            allocated_budget_ns,
        }
    }
}

pub fn validate_plugin_id(plugin_id: &str) -> Result<(), ThrottleError> {
    if plugin_id.is_empty() || plugin_id.len() > MAX_PLUGIN_ID_LEN {
        return Err(ThrottleError::InvalidPluginId);
    }
    if plugin_id.chars().any(char::is_control) {
        return Err(ThrottleError::InvalidPluginId);
    }
    Ok(())
}

pub fn compute_ratio_ppm(elapsed_ns: u64, budget_ns: u64) -> u32 {
    if budget_ns == 0 {
        return u32::MAX;
    }
    let scaled = u128::from(elapsed_ns).saturating_mul(u128::from(PER_MILLION_SCALE));
    let ratio = scaled / u128::from(budget_ns);
    u32::try_from(ratio).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests;
