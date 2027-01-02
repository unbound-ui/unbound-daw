use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WindowVisibilityState {
    Visible,
    Occluded,
    Minimized,
    Detached,
}

impl WindowVisibilityState {
    pub fn as_tier(self) -> ThrottleTier {
        match self {
            Self::Visible => ThrottleTier::Interactive,
            Self::Occluded => ThrottleTier::ThrottledOccluded,
            Self::Minimized => ThrottleTier::DormantMinimized,
            Self::Detached => ThrottleTier::Suspended,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThrottleTier {
    Interactive,
    ThrottledOccluded,
    DormantMinimized,
    Suspended,
}

impl ThrottleTier {
    fn rank(self) -> u8 {
        match self {
            Self::Interactive => 0,
            Self::ThrottledOccluded => 1,
            Self::DormantMinimized => 2,
            Self::Suspended => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimerPriority {
    High,
    Normal,
    Low,
}

impl TimerPriority {
    fn rank(self) -> u8 {
        match self {
            Self::High => 0,
            Self::Normal => 1,
            Self::Low => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PenaltyState {
    Healthy,
    Warned,
    Penalized,
    Suspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeferReason {
    BudgetCircuitOpen,
    WindowSuspended,
    PenaltyCooldown,
    EstimatedCostExceedsRemaining,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescePolicy {
    pub slot_quantum_us: u64,
    pub stagger_step_us: u64,
    pub max_coalesce_drift_us: u64,
    pub visible_interval_us: u64,
    pub occluded_interval_us: u64,
    pub minimized_interval_us: u64,
    pub frame_budget_us: u64,
    pub per_plugin_soft_limit_us: u64,
    pub overrun_strike_threshold: u32,
    pub suspend_strike_threshold: u32,
    pub recovery_clean_ticks: u32,
    pub penalty_multiplier_max: u32,
    pub cooldown_us: u64,
}

impl CoalescePolicy {
    pub fn default_spec() -> Self {
        Self {
            slot_quantum_us: 2_000,
            stagger_step_us: 250,
            max_coalesce_drift_us: 4_000,
            visible_interval_us: 16_667,
            occluded_interval_us: 66_667,
            minimized_interval_us: 1_000_000,
            frame_budget_us: 4_000,
            per_plugin_soft_limit_us: 800,
            overrun_strike_threshold: 3,
            suspend_strike_threshold: 6,
            recovery_clean_ticks: 4,
            penalty_multiplier_max: 8,
            cooldown_us: 2_000_000,
        }
    }

    pub fn validate(&self) -> Result<(), IdleTimerError> {
        if self.slot_quantum_us == 0 {
            return Err(IdleTimerError::InvalidPolicy("时间片量化步长必须大于零"));
        }
        if self.visible_interval_us == 0
            || self.occluded_interval_us == 0
            || self.minimized_interval_us == 0
        {
            return Err(IdleTimerError::InvalidPolicy("窗口分档间隔必须大于零"));
        }
        if self.occluded_interval_us < self.visible_interval_us
            || self.minimized_interval_us < self.occluded_interval_us
        {
            return Err(IdleTimerError::InvalidPolicy(
                "窗口分档间隔必须满足可见 <= 遮挡 <= 最小化",
            ));
        }
        if self.frame_budget_us == 0 {
            return Err(IdleTimerError::InvalidPolicy("单帧微秒预算必须大于零"));
        }
        if self.per_plugin_soft_limit_us == 0 {
            return Err(IdleTimerError::InvalidPolicy("单插件软限额必须大于零"));
        }
        if self.per_plugin_soft_limit_us > self.frame_budget_us {
            return Err(IdleTimerError::InvalidPolicy(
                "单插件软限额不能超过单帧总预算",
            ));
        }
        if self.overrun_strike_threshold == 0 {
            return Err(IdleTimerError::InvalidPolicy("超时惩罚阈值必须大于零"));
        }
        if self.suspend_strike_threshold < self.overrun_strike_threshold {
            return Err(IdleTimerError::InvalidPolicy(
                "熔断挂起阈值必须大于或等于超时惩罚阈值",
            ));
        }
        if self.recovery_clean_ticks == 0 {
            return Err(IdleTimerError::InvalidPolicy("恢复达标次数必须大于零"));
        }
        if self.penalty_multiplier_max == 0 {
            return Err(IdleTimerError::InvalidPolicy("惩罚最大倍频必须大于零"));
        }
        Ok(())
    }

    pub fn tier_interval_us(&self, tier: ThrottleTier) -> Option<u64> {
        match tier {
            ThrottleTier::Interactive => Some(self.visible_interval_us),
            ThrottleTier::ThrottledOccluded => Some(self.occluded_interval_us),
            ThrottleTier::DormantMinimized => Some(self.minimized_interval_us),
            ThrottleTier::Suspended => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdleTimerError {
    EmptyPluginId,
    DuplicatePluginId(String),
    UnknownPluginId(String),
    InvalidPolicy(&'static str),
    InvalidInterval,
    ClockRegression { previous_us: u64, current_us: u64 },
    PluginNotInPlan(String),
    DuplicateExecution(String),
}

impl fmt::Display for IdleTimerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginId => write!(f, "插件标识不能为空"),
            Self::DuplicatePluginId(id) => write!(f, "插件标识已存在: {id}"),
            Self::UnknownPluginId(id) => write!(f, "未找到插件记录: {id}"),
            Self::InvalidPolicy(reason) => write!(f, "调度策略参数无效: {reason}"),
            Self::InvalidInterval => write!(f, "定时器请求间隔必须大于零"),
            Self::ClockRegression {
                previous_us,
                current_us,
            } => write!(
                f,
                "调度时钟发生回退: 上一时刻 {previous_us} 微秒，当前时刻 {current_us} 微秒"
            ),
            Self::PluginNotInPlan(id) => write!(f, "插件不在本帧调度计划内: {id}"),
            Self::DuplicateExecution(id) => write!(f, "同一帧内重复提交插件执行结果: {id}"),
        }
    }
}

impl Error for IdleTimerError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginGuiTimerSpec {
    pub plugin_id: String,
    pub requested_interval_us: u64,
    pub priority: TimerPriority,
    pub visibility: WindowVisibilityState,
    pub phase_hint_us: u64,
    pub allow_coalesce: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginTimerRecord {
    pub spec: PluginGuiTimerSpec,
    pub effective_tier: ThrottleTier,
    pub effective_interval_us: u64,
    pub phase_offset_us: u64,
    pub next_due_us: u64,
    pub last_run_us: Option<u64>,
    pub last_cost_us: u64,
    pub ema_cost_us: u64,
    pub overrun_strikes: u32,
    pub clean_ticks: u32,
    pub penalty_multiplier: u32,
    pub penalty_state: PenaltyState,
    pub cooldown_until_us: Option<u64>,
    pub total_runs: u64,
    pub total_overruns: u64,
    pub total_deferred_ticks: u64,
    pub total_coalesced_skips: u64,
    pub max_observed_cost_us: u64,
}

impl PluginTimerRecord {
    fn estimated_cost_us(&self, soft_limit_us: u64) -> u64 {
        if self.ema_cost_us > 0 {
            self.ema_cost_us
        } else {
            (soft_limit_us / 2).max(1)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledSlot {
    pub plugin_id: String,
    pub scheduled_due_us: u64,
    pub coalesced_slot_us: u64,
    pub phase_offset_us: u64,
    pub tier: ThrottleTier,
    pub priority: TimerPriority,
    pub estimated_cost_us: u64,
    pub allocated_slice_us: u64,
    pub deferred: bool,
    pub defer_reason: Option<DeferReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameDispatchPlan {
    pub frame_now_us: u64,
    pub frame_budget_us: u64,
    pub estimated_total_us: u64,
    pub circuit_tripped: bool,
    pub active_slots: Vec<ScheduledSlot>,
    pub deferred_slots: Vec<ScheduledSlot>,
    pub coalesced_groups: BTreeMap<u64, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginExecutionOutcome {
    pub plugin_id: String,
    pub actual_cost_us: u64,
    pub now_us: u64,
    pub penalty_state_after: PenaltyState,
    pub penalty_multiplier_after: u32,
    pub triggered_overrun: bool,
    pub triggered_suspend: bool,
    pub recovered_tier: bool,
    pub next_due_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameCommitSummary {
    pub frame_now_us: u64,
    pub budget_us: u64,
    pub actual_total_us: u64,
    pub remaining_budget_us: u64,
    pub circuit_tripped: bool,
    pub executed_count: usize,
    pub overrun_count: usize,
    pub suspended_count: usize,
    pub outcomes: Vec<PluginExecutionOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerSnapshot {
    pub plugin_count: usize,
    pub visible_count: usize,
    pub occluded_count: usize,
    pub minimized_count: usize,
    pub detached_count: usize,
    pub penalized_count: usize,
    pub suspended_count: usize,
    pub last_clock_us: u64,
    pub total_frames_planned: u64,
    pub total_circuit_trips: u64,
    pub total_coalesced_ticks: u64,
    pub plugin_tiers: BTreeMap<String, ThrottleTier>,
    pub plugin_penalties: BTreeMap<String, PenaltyState>,
}

#[derive(Debug, Clone)]
pub struct IdleTimerBudgetScheduler {
    policy: CoalescePolicy,
    plugins: BTreeMap<String, PluginTimerRecord>,
    last_clock_us: u64,
    total_frames_planned: u64,
    total_circuit_trips: u64,
    total_coalesced_ticks: u64,
}

impl IdleTimerBudgetScheduler {
    pub fn new(policy: CoalescePolicy) -> Result<Self, IdleTimerError> {
        policy.validate()?;
        Ok(Self {
            policy,
            plugins: BTreeMap::new(),
            last_clock_us: 0,
            total_frames_planned: 0,
            total_circuit_trips: 0,
            total_coalesced_ticks: 0,
        })
    }

    pub fn policy(&self) -> &CoalescePolicy {
        &self.policy
    }

    pub fn register_plugin(
        &mut self,
        spec: PluginGuiTimerSpec,
        now_us: u64,
    ) -> Result<(), IdleTimerError> {
        if spec.plugin_id.trim().is_empty() {
            return Err(IdleTimerError::EmptyPluginId);
        }
        if spec.requested_interval_us == 0 {
            return Err(IdleTimerError::InvalidInterval);
        }
        if self.plugins.contains_key(&spec.plugin_id) {
            return Err(IdleTimerError::DuplicatePluginId(spec.plugin_id));
        }
        self.check_clock(now_us)?;

        let tier = spec.visibility.as_tier();
        let effective_interval_us =
            self.compute_effective_interval(tier, spec.requested_interval_us, 1);
        let plugin_id = spec.plugin_id.clone();
        let initial_phase = spec.phase_hint_us % self.policy.slot_quantum_us.max(1);

        let record = PluginTimerRecord {
            spec,
            effective_tier: tier,
            effective_interval_us,
            phase_offset_us: initial_phase,
            next_due_us: now_us.saturating_add(initial_phase),
            last_run_us: None,
            last_cost_us: 0,
            ema_cost_us: 0,
            overrun_strikes: 0,
            clean_ticks: 0,
            penalty_multiplier: 1,
            penalty_state: PenaltyState::Healthy,
            cooldown_until_us: None,
            total_runs: 0,
            total_overruns: 0,
            total_deferred_ticks: 0,
            total_coalesced_skips: 0,
            max_observed_cost_us: 0,
        };

        self.plugins.insert(plugin_id, record);
        self.recompute_phase_stagger();
        Ok(())
    }

    pub fn unregister_plugin(
        &mut self,
        plugin_id: &str,
    ) -> Result<PluginTimerRecord, IdleTimerError> {
        let removed = self
            .plugins
            .remove(plugin_id)
            .ok_or_else(|| IdleTimerError::UnknownPluginId(plugin_id.to_string()))?;
        self.recompute_phase_stagger();
        Ok(removed)
    }

    pub fn update_visibility(
        &mut self,
        plugin_id: &str,
        visibility: WindowVisibilityState,
        now_us: u64,
    ) -> Result<ThrottleTier, IdleTimerError> {
        self.check_clock(now_us)?;
        let base_interval = {
            let record = self
                .plugins
                .get_mut(plugin_id)
                .ok_or_else(|| IdleTimerError::UnknownPluginId(plugin_id.to_string()))?;
            record.spec.visibility = visibility;
            let tier = visibility.as_tier();
            record.effective_tier = tier;
            let effective = compute_effective_interval_raw(
                &self.policy,
                tier,
                record.spec.requested_interval_us,
                record.penalty_multiplier,
            );
            record.effective_interval_us = effective;
            if tier == ThrottleTier::Suspended {
                record.next_due_us = u64::MAX;
            } else {
                let candidate = now_us
                    .saturating_add(effective)
                    .saturating_add(record.phase_offset_us);
                record.next_due_us = record.next_due_us.min(candidate);
            }
            tier
        };
        self.recompute_phase_stagger();
        Ok(base_interval)
    }

    pub fn update_requested_interval(
        &mut self,
        plugin_id: &str,
        interval_us: u64,
        now_us: u64,
    ) -> Result<u64, IdleTimerError> {
        if interval_us == 0 {
            return Err(IdleTimerError::InvalidInterval);
        }
        self.check_clock(now_us)?;
        let record = self
            .plugins
            .get_mut(plugin_id)
            .ok_or_else(|| IdleTimerError::UnknownPluginId(plugin_id.to_string()))?;
        record.spec.requested_interval_us = interval_us;
        let effective = compute_effective_interval_raw(
            &self.policy,
            record.effective_tier,
            interval_us,
            record.penalty_multiplier,
        );
        record.effective_interval_us = effective;
        if record.effective_tier != ThrottleTier::Suspended {
            let cap = now_us.saturating_add(effective);
            if record.next_due_us > cap {
                record.next_due_us = cap;
            }
        }
        Ok(effective)
    }

    pub fn recompute_phase_stagger(&mut self) {
        let mut ordered: Vec<(u8, u8, String)> = self
            .plugins
            .values()
            .map(|r| {
                (
                    r.effective_tier.rank(),
                    r.spec.priority.rank(),
                    r.spec.plugin_id.clone(),
                )
            })
            .collect();
        ordered.sort();

        let quantum = self.policy.slot_quantum_us.max(1);
        let step = self.policy.stagger_step_us;
        let mut tier_counters: BTreeMap<u8, u64> = BTreeMap::new();

        for (tier_rank, _prio_rank, id) in ordered {
            let idx = tier_counters.entry(tier_rank).or_insert(0);
            if let Some(record) = self.plugins.get_mut(&id) {
                let stagger = idx.saturating_mul(step);
                let combined = record.spec.phase_hint_us.saturating_add(stagger);
                record.phase_offset_us = combined % quantum;
            }
            *idx = idx.saturating_add(1);
        }
    }

    pub fn plan_frame(&mut self, now_us: u64) -> Result<FrameDispatchPlan, IdleTimerError> {
        self.check_clock(now_us)?;
        self.last_clock_us = now_us;
        self.total_frames_planned = self.total_frames_planned.saturating_add(1);

        let quantum = self.policy.slot_quantum_us.max(1);
        let drift = self.policy.max_coalesce_drift_us;
        let soft_limit = self.policy.per_plugin_soft_limit_us;

        let mut candidates: Vec<(u8, u8, u64, String)> = Vec::new();
        let mut deferred_slots: Vec<ScheduledSlot> = Vec::new();

        for record in self.plugins.values_mut() {
            if record.penalty_state == PenaltyState::Suspended {
                if let Some(until) = record.cooldown_until_us {
                    if now_us >= until {
                        record.penalty_state = PenaltyState::Penalized;
                        record.cooldown_until_us = None;
                        record.clean_ticks = 0;
                    } else {
                        deferred_slots.push(ScheduledSlot {
                            plugin_id: record.spec.plugin_id.clone(),
                            scheduled_due_us: record.next_due_us,
                            coalesced_slot_us: align_to_slot(now_us, quantum),
                            phase_offset_us: record.phase_offset_us,
                            tier: record.effective_tier,
                            priority: record.spec.priority,
                            estimated_cost_us: record.estimated_cost_us(soft_limit),
                            allocated_slice_us: 0,
                            deferred: true,
                            defer_reason: Some(DeferReason::PenaltyCooldown),
                        });
                        record.total_deferred_ticks = record.total_deferred_ticks.saturating_add(1);
                        continue;
                    }
                }
            }

            if record.effective_tier == ThrottleTier::Suspended {
                deferred_slots.push(ScheduledSlot {
                    plugin_id: record.spec.plugin_id.clone(),
                    scheduled_due_us: record.next_due_us,
                    coalesced_slot_us: align_to_slot(now_us, quantum),
                    phase_offset_us: record.phase_offset_us,
                    tier: record.effective_tier,
                    priority: record.spec.priority,
                    estimated_cost_us: 0,
                    allocated_slice_us: 0,
                    deferred: true,
                    defer_reason: Some(DeferReason::WindowSuspended),
                });
                continue;
            }

            let trigger_horizon = if record.spec.allow_coalesce {
                now_us.saturating_add(drift)
            } else {
                now_us
            };

            if record.next_due_us <= trigger_horizon {
                candidates.push((
                    record.spec.priority.rank(),
                    record.effective_tier.rank(),
                    record.next_due_us,
                    record.spec.plugin_id.clone(),
                ));
            }
        }

        candidates.sort();

        let mut active_slots: Vec<ScheduledSlot> = Vec::new();
        let mut coalesced_groups: BTreeMap<u64, Vec<String>> = BTreeMap::new();
        let mut estimated_total_us: u64 = 0;
        let mut circuit_tripped = false;

        for (_prio_rank, _tier_rank, due_us, plugin_id) in candidates {
            let Some(record) = self.plugins.get_mut(&plugin_id) else {
                continue;
            };
            let est = record.estimated_cost_us(soft_limit);
            let slot_bucket = if record.spec.allow_coalesce {
                align_to_slot(due_us.max(now_us), quantum).saturating_add(record.phase_offset_us)
            } else {
                due_us.max(now_us)
            };

            if circuit_tripped {
                record.total_deferred_ticks = record.total_deferred_ticks.saturating_add(1);
                record.next_due_us = now_us.saturating_add(quantum);
                deferred_slots.push(ScheduledSlot {
                    plugin_id: plugin_id.clone(),
                    scheduled_due_us: due_us,
                    coalesced_slot_us: slot_bucket,
                    phase_offset_us: record.phase_offset_us,
                    tier: record.effective_tier,
                    priority: record.spec.priority,
                    estimated_cost_us: est,
                    allocated_slice_us: 0,
                    deferred: true,
                    defer_reason: Some(DeferReason::BudgetCircuitOpen),
                });
                continue;
            }

            let next_total = estimated_total_us.saturating_add(est);
            if next_total > self.policy.frame_budget_us {
                circuit_tripped = true;
                self.total_circuit_trips = self.total_circuit_trips.saturating_add(1);
                record.total_deferred_ticks = record.total_deferred_ticks.saturating_add(1);
                record.next_due_us = now_us.saturating_add(quantum);
                deferred_slots.push(ScheduledSlot {
                    plugin_id: plugin_id.clone(),
                    scheduled_due_us: due_us,
                    coalesced_slot_us: slot_bucket,
                    phase_offset_us: record.phase_offset_us,
                    tier: record.effective_tier,
                    priority: record.spec.priority,
                    estimated_cost_us: est,
                    allocated_slice_us: 0,
                    deferred: true,
                    defer_reason: Some(DeferReason::EstimatedCostExceedsRemaining),
                });
                continue;
            }

            if due_us > now_us && record.spec.allow_coalesce {
                record.total_coalesced_skips = record.total_coalesced_skips.saturating_add(1);
                self.total_coalesced_ticks = self.total_coalesced_ticks.saturating_add(1);
            }

            let remaining = self
                .policy
                .frame_budget_us
                .saturating_sub(estimated_total_us);
            let allocated = soft_limit.min(remaining).max(est);
            estimated_total_us = next_total;

            coalesced_groups
                .entry(slot_bucket)
                .or_default()
                .push(plugin_id.clone());

            active_slots.push(ScheduledSlot {
                plugin_id,
                scheduled_due_us: due_us,
                coalesced_slot_us: slot_bucket,
                phase_offset_us: record.phase_offset_us,
                tier: record.effective_tier,
                priority: record.spec.priority,
                estimated_cost_us: est,
                allocated_slice_us: allocated,
                deferred: false,
                defer_reason: None,
            });
        }

        Ok(FrameDispatchPlan {
            frame_now_us: now_us,
            frame_budget_us: self.policy.frame_budget_us,
            estimated_total_us,
            circuit_tripped,
            active_slots,
            deferred_slots,
            coalesced_groups,
        })
    }

    pub fn commit_frame(
        &mut self,
        plan: &FrameDispatchPlan,
        executions: &[(String, u64)],
        now_us: u64,
    ) -> Result<FrameCommitSummary, IdleTimerError> {
        self.check_clock(now_us)?;
        self.last_clock_us = now_us;

        let allowed_ids: BTreeSet<&str> = plan
            .active_slots
            .iter()
            .map(|s| s.plugin_id.as_str())
            .collect();
        let mut seen_ids: BTreeSet<&str> = BTreeSet::new();

        let mut actual_total_us: u64 = 0;
        for (id, cost) in executions {
            if !self.plugins.contains_key(id.as_str()) {
                return Err(IdleTimerError::UnknownPluginId(id.clone()));
            }
            if !allowed_ids.contains(id.as_str()) {
                return Err(IdleTimerError::PluginNotInPlan(id.clone()));
            }
            if !seen_ids.insert(id.as_str()) {
                return Err(IdleTimerError::DuplicateExecution(id.clone()));
            }
            actual_total_us = actual_total_us.saturating_add(*cost);
        }

        let frame_over_budget = actual_total_us > self.policy.frame_budget_us;
        let circuit_tripped = plan.circuit_tripped || frame_over_budget;
        let mut overrun_count: usize = 0;
        let mut suspended_count: usize = 0;
        let mut outcomes: Vec<PluginExecutionOutcome> = Vec::with_capacity(executions.len());

        for (id, actual_cost_us) in executions {
            let Some(record) = self.plugins.get_mut(id) else {
                continue;
            };

            record.last_run_us = Some(now_us);
            record.last_cost_us = *actual_cost_us;
            record.max_observed_cost_us = record.max_observed_cost_us.max(*actual_cost_us);
            record.ema_cost_us = if record.ema_cost_us == 0 {
                *actual_cost_us
            } else {
                record
                    .ema_cost_us
                    .saturating_mul(3)
                    .saturating_add(*actual_cost_us)
                    / 4
            };
            record.total_runs = record.total_runs.saturating_add(1);

            let is_overrun = *actual_cost_us > self.policy.per_plugin_soft_limit_us
                || (frame_over_budget
                    && *actual_cost_us >= self.policy.per_plugin_soft_limit_us / 2);

            let mut triggered_overrun = false;
            let mut triggered_suspend = false;
            let mut recovered_tier = false;

            if is_overrun {
                triggered_overrun = true;
                overrun_count = overrun_count.saturating_add(1);
                record.total_overruns = record.total_overruns.saturating_add(1);
                record.overrun_strikes = record.overrun_strikes.saturating_add(1);
                record.clean_ticks = 0;

                if record.overrun_strikes >= self.policy.suspend_strike_threshold {
                    record.penalty_state = PenaltyState::Suspended;
                    record.penalty_multiplier = record
                        .penalty_multiplier
                        .saturating_mul(2)
                        .min(self.policy.penalty_multiplier_max)
                        .max(1);
                    record.cooldown_until_us = Some(now_us.saturating_add(self.policy.cooldown_us));
                    triggered_suspend = true;
                    suspended_count = suspended_count.saturating_add(1);
                } else if record.overrun_strikes >= self.policy.overrun_strike_threshold {
                    record.penalty_state = PenaltyState::Penalized;
                    record.penalty_multiplier = record
                        .penalty_multiplier
                        .saturating_mul(2)
                        .min(self.policy.penalty_multiplier_max)
                        .max(1);
                } else {
                    record.penalty_state = PenaltyState::Warned;
                }
            } else {
                record.clean_ticks = record.clean_ticks.saturating_add(1);
                if record.clean_ticks >= self.policy.recovery_clean_ticks {
                    record.clean_ticks = 0;
                    if record.overrun_strikes > 0 || record.penalty_multiplier > 1 {
                        record.overrun_strikes = record.overrun_strikes.saturating_sub(1);
                        record.penalty_multiplier = (record.penalty_multiplier / 2).max(1);
                        if record.penalty_multiplier == 1 && record.overrun_strikes == 0 {
                            record.penalty_state = PenaltyState::Healthy;
                        } else if record.overrun_strikes < self.policy.overrun_strike_threshold {
                            record.penalty_state = PenaltyState::Warned;
                        } else {
                            record.penalty_state = PenaltyState::Penalized;
                        }
                        recovered_tier = true;
                    }
                }
            }

            let effective = compute_effective_interval_raw(
                &self.policy,
                record.effective_tier,
                record.spec.requested_interval_us,
                record.penalty_multiplier,
            );
            record.effective_interval_us = effective;

            let next_due = if let Some(until) = record.cooldown_until_us {
                until.saturating_add(record.phase_offset_us)
            } else if record.effective_tier == ThrottleTier::Suspended {
                u64::MAX
            } else {
                now_us
                    .saturating_add(effective)
                    .saturating_add(record.phase_offset_us)
            };
            record.next_due_us = next_due;

            outcomes.push(PluginExecutionOutcome {
                plugin_id: id.clone(),
                actual_cost_us: *actual_cost_us,
                now_us,
                penalty_state_after: record.penalty_state,
                penalty_multiplier_after: record.penalty_multiplier,
                triggered_overrun,
                triggered_suspend,
                recovered_tier,
                next_due_us: next_due,
            });
        }

        if frame_over_budget && !plan.circuit_tripped {
            self.total_circuit_trips = self.total_circuit_trips.saturating_add(1);
        }

        Ok(FrameCommitSummary {
            frame_now_us: now_us,
            budget_us: self.policy.frame_budget_us,
            actual_total_us,
            remaining_budget_us: self.policy.frame_budget_us.saturating_sub(actual_total_us),
            circuit_tripped,
            executed_count: executions.len(),
            overrun_count,
            suspended_count,
            outcomes,
        })
    }

    pub fn next_wakeup_us(&self) -> Option<u64> {
        self.plugins
            .values()
            .filter(|r| r.effective_tier != ThrottleTier::Suspended)
            .map(|r| {
                if let Some(until) = r.cooldown_until_us {
                    until.saturating_add(r.phase_offset_us)
                } else {
                    r.next_due_us
                }
            })
            .filter(|t| *t < u64::MAX)
            .min()
    }

    pub fn plugin_record(&self, plugin_id: &str) -> Option<&PluginTimerRecord> {
        self.plugins.get(plugin_id)
    }

    pub fn snapshot(&self) -> SchedulerSnapshot {
        let mut visible_count = 0;
        let mut occluded_count = 0;
        let mut minimized_count = 0;
        let mut detached_count = 0;
        let mut penalized_count = 0;
        let mut suspended_count = 0;
        let mut plugin_tiers = BTreeMap::new();
        let mut plugin_penalties = BTreeMap::new();

        for (id, record) in &self.plugins {
            match record.spec.visibility {
                WindowVisibilityState::Visible => visible_count += 1,
                WindowVisibilityState::Occluded => occluded_count += 1,
                WindowVisibilityState::Minimized => minimized_count += 1,
                WindowVisibilityState::Detached => detached_count += 1,
            }
            match record.penalty_state {
                PenaltyState::Penalized => penalized_count += 1,
                PenaltyState::Suspended => suspended_count += 1,
                PenaltyState::Healthy | PenaltyState::Warned => {}
            }
            plugin_tiers.insert(id.clone(), record.effective_tier);
            plugin_penalties.insert(id.clone(), record.penalty_state);
        }

        SchedulerSnapshot {
            plugin_count: self.plugins.len(),
            visible_count,
            occluded_count,
            minimized_count,
            detached_count,
            penalized_count,
            suspended_count,
            last_clock_us: self.last_clock_us,
            total_frames_planned: self.total_frames_planned,
            total_circuit_trips: self.total_circuit_trips,
            total_coalesced_ticks: self.total_coalesced_ticks,
            plugin_tiers,
            plugin_penalties,
        }
    }

    fn check_clock(&self, now_us: u64) -> Result<(), IdleTimerError> {
        if now_us < self.last_clock_us {
            return Err(IdleTimerError::ClockRegression {
                previous_us: self.last_clock_us,
                current_us: now_us,
            });
        }
        Ok(())
    }

    fn compute_effective_interval(
        &self,
        tier: ThrottleTier,
        requested_interval_us: u64,
        penalty_multiplier: u32,
    ) -> u64 {
        compute_effective_interval_raw(
            &self.policy,
            tier,
            requested_interval_us,
            penalty_multiplier,
        )
    }
}

fn compute_effective_interval_raw(
    policy: &CoalescePolicy,
    tier: ThrottleTier,
    requested_interval_us: u64,
    penalty_multiplier: u32,
) -> u64 {
    match policy.tier_interval_us(tier) {
        Some(tier_floor) => {
            let base = tier_floor.max(requested_interval_us);
            base.saturating_mul(u64::from(penalty_multiplier.max(1)))
        }
        None => u64::MAX,
    }
}

fn align_to_slot(timestamp_us: u64, quantum_us: u64) -> u64 {
    let q = quantum_us.max(1);
    let rem = timestamp_us % q;
    if rem == 0 {
        timestamp_us
    } else {
        timestamp_us.saturating_add(q - rem)
    }
}

#[cfg(test)]
mod tests;
