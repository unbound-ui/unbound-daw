use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

pub const MAX_EXTENSION_ID_LEN: usize = 64;
pub const FULL_RATIO_BPS: u32 = 10_000;
pub const FULL_WET_GAIN_PERMILLE: u16 = 1_000;
pub const DEFAULT_WARNING_RATIO_BPS: u32 = 7_000;
pub const DEFAULT_MAX_RATIO_BPS: u32 = 8_500;
pub const DEFAULT_CONSECUTIVE_OVER_BUDGET_LIMIT: u32 = 3;
pub const DEFAULT_MAX_BYPASS_ROUNDS_BEFORE_ISOLATE: u32 = 3;
pub const DEFAULT_INITIAL_COOLDOWN_CYCLES: u32 = 4;
pub const DEFAULT_MAX_COOLDOWN_CYCLES: u32 = 64;
pub const DEFAULT_COOLDOWN_BACKOFF_MULTIPLIER: u32 = 2;
pub const DEFAULT_RECOVERY_PROBE_CYCLES: u32 = 2;
pub const DEFAULT_SMOOTH_BYPASS_RAMP_FRAMES: u32 = 64;
pub const DEFAULT_MAX_MEMORY_BYTES: u64 = 64 * 1024 * 1024;
pub const DEFAULT_MAX_SINGLE_ALLOC_BYTES: u64 = 8 * 1024 * 1024;
pub const DEFAULT_MAX_HANDLES: u32 = 128;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuotaGuardState {
    Active,
    Warning,
    SafeBypass,
    FaultIsolated,
}

impl QuotaGuardState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "正常运行",
            Self::Warning => "预算预警",
            Self::SafeBypass => "安全旁路退避",
            Self::FaultIsolated => "故障隔离",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Warning => 1,
            Self::SafeBypass => 2,
            Self::FaultIsolated => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuotaGuardError {
    EmptyExtensionId,
    ExtensionIdTooLong,
    InvalidRatioBounds,
    InvalidBackoffConfig,
    InvalidMemoryConfig,
    InvalidHandleLimit,
    InvalidCallbackPeriod,
    InvalidAllocationSize,
    DuplicateAllocationId,
    UnknownAllocationId,
    SingleAllocationExceeded,
    TotalMemoryExceeded,
    DuplicateHandleId,
    UnknownHandleId,
    HandleLimitExceeded,
    GuardBypassed,
    GuardFaultIsolated,
    AllocationOverflow,
}

impl fmt::Display for QuotaGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyExtensionId => "扩展标识不能为空",
            Self::ExtensionIdTooLong => "扩展标识长度超出上限",
            Self::InvalidRatioBounds => "回调时间占比阈值配置无效",
            Self::InvalidBackoffConfig => "熔断退避参数配置无效",
            Self::InvalidMemoryConfig => "内存配额参数配置无效",
            Self::InvalidHandleLimit => "句柄上限必须大于零",
            Self::InvalidCallbackPeriod => "回调周期时长必须大于零",
            Self::InvalidAllocationSize => "单次内存申请字节数必须大于零",
            Self::DuplicateAllocationId => "内存分配编号已存在",
            Self::UnknownAllocationId => "未找到对应的内存分配记录",
            Self::SingleAllocationExceeded => "单次内存申请超出配额上限",
            Self::TotalMemoryExceeded => "累计内存占用超出配额上限",
            Self::DuplicateHandleId => "资源句柄编号已存在",
            Self::UnknownHandleId => "未找到对应的资源句柄记录",
            Self::HandleLimitExceeded => "活动句柄数量超出配额上限",
            Self::GuardBypassed => "扩展处于安全旁路退避状态",
            Self::GuardFaultIsolated => "扩展已进入故障隔离状态",
            Self::AllocationOverflow => "内存累计计数发生溢出",
        };
        f.write_str(message)
    }
}

impl std::error::Error for QuotaGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaPolicy {
    pub warning_ratio_bps: u32,
    pub max_ratio_bps: u32,
    pub consecutive_over_budget_limit: u32,
    pub max_bypass_rounds_before_isolate: u32,
    pub initial_cooldown_cycles: u32,
    pub max_cooldown_cycles: u32,
    pub cooldown_backoff_multiplier: u32,
    pub recovery_probe_cycles: u32,
    pub smooth_bypass_ramp_frames: u32,
    pub max_memory_bytes: u64,
    pub max_single_alloc_bytes: u64,
    pub max_handles: u32,
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            warning_ratio_bps: DEFAULT_WARNING_RATIO_BPS,
            max_ratio_bps: DEFAULT_MAX_RATIO_BPS,
            consecutive_over_budget_limit: DEFAULT_CONSECUTIVE_OVER_BUDGET_LIMIT,
            max_bypass_rounds_before_isolate: DEFAULT_MAX_BYPASS_ROUNDS_BEFORE_ISOLATE,
            initial_cooldown_cycles: DEFAULT_INITIAL_COOLDOWN_CYCLES,
            max_cooldown_cycles: DEFAULT_MAX_COOLDOWN_CYCLES,
            cooldown_backoff_multiplier: DEFAULT_COOLDOWN_BACKOFF_MULTIPLIER,
            recovery_probe_cycles: DEFAULT_RECOVERY_PROBE_CYCLES,
            smooth_bypass_ramp_frames: DEFAULT_SMOOTH_BYPASS_RAMP_FRAMES,
            max_memory_bytes: DEFAULT_MAX_MEMORY_BYTES,
            max_single_alloc_bytes: DEFAULT_MAX_SINGLE_ALLOC_BYTES,
            max_handles: DEFAULT_MAX_HANDLES,
        }
    }
}

impl QuotaPolicy {
    pub fn validate(&self) -> Result<(), QuotaGuardError> {
        if self.warning_ratio_bps == 0
            || self.max_ratio_bps == 0
            || self.max_ratio_bps > FULL_RATIO_BPS
            || self.warning_ratio_bps > self.max_ratio_bps
        {
            return Err(QuotaGuardError::InvalidRatioBounds);
        }
        if self.consecutive_over_budget_limit == 0
            || self.max_bypass_rounds_before_isolate == 0
            || self.initial_cooldown_cycles == 0
            || self.max_cooldown_cycles < self.initial_cooldown_cycles
            || self.cooldown_backoff_multiplier == 0
            || self.recovery_probe_cycles == 0
            || self.smooth_bypass_ramp_frames == 0
        {
            return Err(QuotaGuardError::InvalidBackoffConfig);
        }
        if self.max_memory_bytes == 0
            || self.max_single_alloc_bytes == 0
            || self.max_single_alloc_bytes > self.max_memory_bytes
        {
            return Err(QuotaGuardError::InvalidMemoryConfig);
        }
        if self.max_handles == 0 {
            return Err(QuotaGuardError::InvalidHandleLimit);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackCycleSample {
    pub elapsed_ns: u64,
    pub period_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallbackCycleOutcome {
    pub ratio_bps: u32,
    pub warning: bool,
    pub over_budget: bool,
    pub state: QuotaGuardState,
    pub smooth_bypass_gain_permille: u16,
    pub cooldown_remaining: u32,
    pub backoff_round: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationRecord {
    pub bytes: u64,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotaAuditSnapshot {
    pub extension_id: String,
    pub state: QuotaGuardState,
    pub total_cycles: u64,
    pub over_budget_cycles: u64,
    pub consecutive_over_budget: u32,
    pub consecutive_healthy_cycles: u32,
    pub last_cycle_elapsed_ns: u64,
    pub last_cycle_period_ns: u64,
    pub last_cycle_ratio_bps: u32,
    pub peak_cycle_ratio_bps: u32,
    pub bypass_enter_count: u32,
    pub backoff_round: u32,
    pub cooldown_remaining: u32,
    pub smooth_bypass_gain_permille: u16,
    pub recovery_ramp_elapsed_frames: u32,
    pub isolate_count: u32,
    pub used_memory_bytes: u64,
    pub peak_memory_bytes: u64,
    pub max_memory_bytes: u64,
    pub active_handles: u32,
    pub peak_handles: u32,
    pub max_handles: u32,
    pub rejected_memory_requests: u64,
    pub rejected_handle_requests: u64,
    pub active_allocation_ids: Vec<u64>,
    pub active_handle_ids: Vec<u64>,
    pub fingerprint_fnv1a64: u64,
}

impl QuotaAuditSnapshot {
    pub fn to_canonical_text(&self) -> String {
        let mut out = String::new();
        out.push_str("extension_id=");
        out.push_str(&self.extension_id);
        out.push_str("\nstate=");
        out.push_str(self.state.label_zh());
        out.push_str(&format!("\ntotal_cycles={}", self.total_cycles));
        out.push_str(&format!("\nover_budget_cycles={}", self.over_budget_cycles));
        out.push_str(&format!(
            "\nconsecutive_over_budget={}",
            self.consecutive_over_budget
        ));
        out.push_str(&format!(
            "\nconsecutive_healthy_cycles={}",
            self.consecutive_healthy_cycles
        ));
        out.push_str(&format!(
            "\nlast_cycle_elapsed_ns={}",
            self.last_cycle_elapsed_ns
        ));
        out.push_str(&format!(
            "\nlast_cycle_period_ns={}",
            self.last_cycle_period_ns
        ));
        out.push_str(&format!(
            "\nlast_cycle_ratio_bps={}",
            self.last_cycle_ratio_bps
        ));
        out.push_str(&format!(
            "\npeak_cycle_ratio_bps={}",
            self.peak_cycle_ratio_bps
        ));
        out.push_str(&format!("\nbypass_enter_count={}", self.bypass_enter_count));
        out.push_str(&format!("\nbackoff_round={}", self.backoff_round));
        out.push_str(&format!("\ncooldown_remaining={}", self.cooldown_remaining));
        out.push_str(&format!(
            "\nsmooth_bypass_gain_permille={}",
            self.smooth_bypass_gain_permille
        ));
        out.push_str(&format!(
            "\nrecovery_ramp_elapsed_frames={}",
            self.recovery_ramp_elapsed_frames
        ));
        out.push_str(&format!("\nisolate_count={}", self.isolate_count));
        out.push_str(&format!("\nused_memory_bytes={}", self.used_memory_bytes));
        out.push_str(&format!("\npeak_memory_bytes={}", self.peak_memory_bytes));
        out.push_str(&format!("\nmax_memory_bytes={}", self.max_memory_bytes));
        out.push_str(&format!("\nactive_handles={}", self.active_handles));
        out.push_str(&format!("\npeak_handles={}", self.peak_handles));
        out.push_str(&format!("\nmax_handles={}", self.max_handles));
        out.push_str(&format!(
            "\nrejected_memory_requests={}",
            self.rejected_memory_requests
        ));
        out.push_str(&format!(
            "\nrejected_handle_requests={}",
            self.rejected_handle_requests
        ));
        out.push_str("\nactive_allocation_ids=");
        append_u64_slice(&mut out, &self.active_allocation_ids);
        out.push_str("\nactive_handle_ids=");
        append_u64_slice(&mut out, &self.active_handle_ids);
        out.push_str(&format!(
            "\nfingerprint_fnv1a64={:016x}\n",
            self.fingerprint_fnv1a64
        ));
        out
    }
}

#[derive(Debug, Clone)]
pub struct ExtensionQuotaGuard {
    extension_id: String,
    policy: QuotaPolicy,
    state: QuotaGuardState,
    total_cycles: u64,
    over_budget_cycles: u64,
    consecutive_over_budget: u32,
    consecutive_healthy_cycles: u32,
    last_cycle_elapsed_ns: u64,
    last_cycle_period_ns: u64,
    last_cycle_ratio_bps: u32,
    peak_cycle_ratio_bps: u32,
    bypass_enter_count: u32,
    backoff_round: u32,
    cooldown_remaining: u32,
    smooth_bypass_gain_permille: u16,
    recovery_ramp_elapsed_frames: u32,
    isolate_count: u32,
    next_alloc_sequence: u64,
    used_memory_bytes: u64,
    peak_memory_bytes: u64,
    allocations: BTreeMap<u64, AllocationRecord>,
    handles: BTreeSet<u64>,
    peak_handles: u32,
    rejected_memory_requests: u64,
    rejected_handle_requests: u64,
}

impl ExtensionQuotaGuard {
    pub fn new(
        extension_id: impl Into<String>,
        policy: QuotaPolicy,
    ) -> Result<Self, QuotaGuardError> {
        let extension_id = extension_id.into();
        let trimmed = extension_id.trim();
        if trimmed.is_empty() {
            return Err(QuotaGuardError::EmptyExtensionId);
        }
        if trimmed.len() > MAX_EXTENSION_ID_LEN {
            return Err(QuotaGuardError::ExtensionIdTooLong);
        }
        policy.validate()?;
        Ok(Self {
            extension_id: trimmed.to_string(),
            policy,
            state: QuotaGuardState::Active,
            total_cycles: 0,
            over_budget_cycles: 0,
            consecutive_over_budget: 0,
            consecutive_healthy_cycles: 0,
            last_cycle_elapsed_ns: 0,
            last_cycle_period_ns: 0,
            last_cycle_ratio_bps: 0,
            peak_cycle_ratio_bps: 0,
            bypass_enter_count: 0,
            backoff_round: 0,
            cooldown_remaining: 0,
            smooth_bypass_gain_permille: FULL_WET_GAIN_PERMILLE,
            recovery_ramp_elapsed_frames: policy.smooth_bypass_ramp_frames,
            isolate_count: 0,
            next_alloc_sequence: 1,
            used_memory_bytes: 0,
            peak_memory_bytes: 0,
            allocations: BTreeMap::new(),
            handles: BTreeSet::new(),
            peak_handles: 0,
            rejected_memory_requests: 0,
            rejected_handle_requests: 0,
        })
    }

    pub fn extension_id(&self) -> &str {
        &self.extension_id
    }

    pub fn policy(&self) -> &QuotaPolicy {
        &self.policy
    }

    pub fn state(&self) -> QuotaGuardState {
        self.state
    }

    pub fn can_execute_callback(&self) -> bool {
        matches!(
            self.state,
            QuotaGuardState::Active | QuotaGuardState::Warning
        )
    }

    pub fn record_callback_cycle(
        &mut self,
        sample: CallbackCycleSample,
    ) -> Result<CallbackCycleOutcome, QuotaGuardError> {
        match self.state {
            QuotaGuardState::SafeBypass => return Err(QuotaGuardError::GuardBypassed),
            QuotaGuardState::FaultIsolated => return Err(QuotaGuardError::GuardFaultIsolated),
            QuotaGuardState::Active | QuotaGuardState::Warning => {}
        }

        let ratio_bps = compute_cycle_ratio_bps(sample.elapsed_ns, sample.period_ns)?;
        self.total_cycles = self.total_cycles.saturating_add(1);
        self.last_cycle_elapsed_ns = sample.elapsed_ns;
        self.last_cycle_period_ns = sample.period_ns;
        self.last_cycle_ratio_bps = ratio_bps;
        if ratio_bps > self.peak_cycle_ratio_bps {
            self.peak_cycle_ratio_bps = ratio_bps;
        }

        let over_budget = ratio_bps > self.policy.max_ratio_bps;
        let warning = !over_budget && ratio_bps >= self.policy.warning_ratio_bps;

        if over_budget {
            self.over_budget_cycles = self.over_budget_cycles.saturating_add(1);
            self.consecutive_over_budget = self.consecutive_over_budget.saturating_add(1);
            self.consecutive_healthy_cycles = 0;

            if self.consecutive_over_budget >= self.policy.consecutive_over_budget_limit {
                self.enter_safe_bypass_or_isolate();
            } else {
                self.state = QuotaGuardState::Warning;
            }
        } else if warning {
            self.consecutive_over_budget = 0;
            self.consecutive_healthy_cycles = 0;
            self.state = QuotaGuardState::Warning;
        } else {
            self.consecutive_over_budget = 0;
            self.consecutive_healthy_cycles = self.consecutive_healthy_cycles.saturating_add(1);
            if self.state == QuotaGuardState::Warning
                && self.consecutive_healthy_cycles >= self.policy.recovery_probe_cycles
            {
                self.state = QuotaGuardState::Active;
                self.backoff_round = 0;
                self.smooth_bypass_gain_permille = FULL_WET_GAIN_PERMILLE;
                self.recovery_ramp_elapsed_frames = self.policy.smooth_bypass_ramp_frames;
            }
        }

        Ok(CallbackCycleOutcome {
            ratio_bps,
            warning,
            over_budget,
            state: self.state,
            smooth_bypass_gain_permille: self.smooth_bypass_gain_permille,
            cooldown_remaining: self.cooldown_remaining,
            backoff_round: self.backoff_round,
        })
    }

    pub fn step_cooldown_cycle(&mut self) -> QuotaGuardState {
        if self.state != QuotaGuardState::SafeBypass {
            return self.state;
        }
        if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
        }
        if self.cooldown_remaining == 0 {
            self.state = QuotaGuardState::Warning;
            self.consecutive_over_budget = 0;
            self.consecutive_healthy_cycles = 0;
            self.recovery_ramp_elapsed_frames = 0;
            self.smooth_bypass_gain_permille = 0;
        }
        self.state
    }

    pub fn advance_recovery_ramp(&mut self, frames: u32) -> u16 {
        if !self.can_execute_callback() {
            self.smooth_bypass_gain_permille = 0;
            return 0;
        }
        self.recovery_ramp_elapsed_frames = self
            .recovery_ramp_elapsed_frames
            .saturating_add(frames)
            .min(self.policy.smooth_bypass_ramp_frames);
        let scaled = u64::from(self.recovery_ramp_elapsed_frames)
            .saturating_mul(u64::from(FULL_WET_GAIN_PERMILLE))
            / u64::from(self.policy.smooth_bypass_ramp_frames);
        let clamped = scaled.min(u64::from(FULL_WET_GAIN_PERMILLE)) as u16;
        self.smooth_bypass_gain_permille = clamped;
        clamped
    }

    pub fn allocate_memory(
        &mut self,
        alloc_id: u64,
        bytes: u64,
    ) -> Result<QuotaAuditSnapshot, QuotaGuardError> {
        match self.state {
            QuotaGuardState::SafeBypass => {
                self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
                return Err(QuotaGuardError::GuardBypassed);
            }
            QuotaGuardState::FaultIsolated => {
                self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
                return Err(QuotaGuardError::GuardFaultIsolated);
            }
            QuotaGuardState::Active | QuotaGuardState::Warning => {}
        }

        if bytes == 0 {
            self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
            return Err(QuotaGuardError::InvalidAllocationSize);
        }
        if self.allocations.contains_key(&alloc_id) {
            self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
            return Err(QuotaGuardError::DuplicateAllocationId);
        }
        if bytes > self.policy.max_single_alloc_bytes {
            self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
            return Err(QuotaGuardError::SingleAllocationExceeded);
        }
        let next_total = match self.used_memory_bytes.checked_add(bytes) {
            Some(total) => total,
            None => {
                self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
                return Err(QuotaGuardError::AllocationOverflow);
            }
        };
        if next_total > self.policy.max_memory_bytes {
            self.rejected_memory_requests = self.rejected_memory_requests.saturating_add(1);
            return Err(QuotaGuardError::TotalMemoryExceeded);
        }

        let sequence = self.next_alloc_sequence;
        self.next_alloc_sequence = self.next_alloc_sequence.saturating_add(1);
        self.allocations
            .insert(alloc_id, AllocationRecord { bytes, sequence });
        self.used_memory_bytes = next_total;
        if self.used_memory_bytes > self.peak_memory_bytes {
            self.peak_memory_bytes = self.used_memory_bytes;
        }
        Ok(self.snapshot())
    }

    pub fn release_memory(&mut self, alloc_id: u64) -> Result<u64, QuotaGuardError> {
        let Some(record) = self.allocations.remove(&alloc_id) else {
            return Err(QuotaGuardError::UnknownAllocationId);
        };
        self.used_memory_bytes = self.used_memory_bytes.saturating_sub(record.bytes);
        Ok(record.bytes)
    }

    pub fn allocation_record(&self, alloc_id: u64) -> Option<AllocationRecord> {
        self.allocations.get(&alloc_id).copied()
    }

    pub fn acquire_handle(
        &mut self,
        handle_id: u64,
    ) -> Result<QuotaAuditSnapshot, QuotaGuardError> {
        match self.state {
            QuotaGuardState::SafeBypass => {
                self.rejected_handle_requests = self.rejected_handle_requests.saturating_add(1);
                return Err(QuotaGuardError::GuardBypassed);
            }
            QuotaGuardState::FaultIsolated => {
                self.rejected_handle_requests = self.rejected_handle_requests.saturating_add(1);
                return Err(QuotaGuardError::GuardFaultIsolated);
            }
            QuotaGuardState::Active | QuotaGuardState::Warning => {}
        }

        if self.handles.contains(&handle_id) {
            self.rejected_handle_requests = self.rejected_handle_requests.saturating_add(1);
            return Err(QuotaGuardError::DuplicateHandleId);
        }
        let active_count = self.handles.len() as u32;
        if active_count >= self.policy.max_handles {
            self.rejected_handle_requests = self.rejected_handle_requests.saturating_add(1);
            return Err(QuotaGuardError::HandleLimitExceeded);
        }

        self.handles.insert(handle_id);
        let new_count = self.handles.len() as u32;
        if new_count > self.peak_handles {
            self.peak_handles = new_count;
        }
        Ok(self.snapshot())
    }

    pub fn release_handle(
        &mut self,
        handle_id: u64,
    ) -> Result<QuotaAuditSnapshot, QuotaGuardError> {
        if !self.handles.remove(&handle_id) {
            return Err(QuotaGuardError::UnknownHandleId);
        }
        Ok(self.snapshot())
    }

    pub fn manual_reset(&mut self) -> QuotaAuditSnapshot {
        self.state = QuotaGuardState::Active;
        self.consecutive_over_budget = 0;
        self.consecutive_healthy_cycles = 0;
        self.backoff_round = 0;
        self.cooldown_remaining = 0;
        self.smooth_bypass_gain_permille = FULL_WET_GAIN_PERMILLE;
        self.recovery_ramp_elapsed_frames = self.policy.smooth_bypass_ramp_frames;
        self.snapshot()
    }

    pub fn snapshot(&self) -> QuotaAuditSnapshot {
        let mut snap = QuotaAuditSnapshot {
            extension_id: self.extension_id.clone(),
            state: self.state,
            total_cycles: self.total_cycles,
            over_budget_cycles: self.over_budget_cycles,
            consecutive_over_budget: self.consecutive_over_budget,
            consecutive_healthy_cycles: self.consecutive_healthy_cycles,
            last_cycle_elapsed_ns: self.last_cycle_elapsed_ns,
            last_cycle_period_ns: self.last_cycle_period_ns,
            last_cycle_ratio_bps: self.last_cycle_ratio_bps,
            peak_cycle_ratio_bps: self.peak_cycle_ratio_bps,
            bypass_enter_count: self.bypass_enter_count,
            backoff_round: self.backoff_round,
            cooldown_remaining: self.cooldown_remaining,
            smooth_bypass_gain_permille: self.smooth_bypass_gain_permille,
            recovery_ramp_elapsed_frames: self.recovery_ramp_elapsed_frames,
            isolate_count: self.isolate_count,
            used_memory_bytes: self.used_memory_bytes,
            peak_memory_bytes: self.peak_memory_bytes,
            max_memory_bytes: self.policy.max_memory_bytes,
            active_handles: self.handles.len() as u32,
            peak_handles: self.peak_handles,
            max_handles: self.policy.max_handles,
            rejected_memory_requests: self.rejected_memory_requests,
            rejected_handle_requests: self.rejected_handle_requests,
            active_allocation_ids: self.allocations.keys().copied().collect(),
            active_handle_ids: self.handles.iter().copied().collect(),
            fingerprint_fnv1a64: 0,
        };
        snap.fingerprint_fnv1a64 = compute_snapshot_fingerprint(&snap);
        snap
    }

    fn enter_safe_bypass_or_isolate(&mut self) {
        self.backoff_round = self.backoff_round.saturating_add(1);
        self.smooth_bypass_gain_permille = 0;
        self.recovery_ramp_elapsed_frames = 0;
        self.consecutive_healthy_cycles = 0;
        if self.backoff_round >= self.policy.max_bypass_rounds_before_isolate {
            self.state = QuotaGuardState::FaultIsolated;
            self.cooldown_remaining = 0;
            self.isolate_count = self.isolate_count.saturating_add(1);
        } else {
            self.state = QuotaGuardState::SafeBypass;
            self.bypass_enter_count = self.bypass_enter_count.saturating_add(1);
            self.cooldown_remaining = compute_backoff_cooldown(&self.policy, self.backoff_round);
        }
    }
}

pub fn compute_cycle_ratio_bps(elapsed_ns: u64, period_ns: u64) -> Result<u32, QuotaGuardError> {
    if period_ns == 0 {
        return Err(QuotaGuardError::InvalidCallbackPeriod);
    }
    let ratio =
        u128::from(elapsed_ns).saturating_mul(u128::from(FULL_RATIO_BPS)) / u128::from(period_ns);
    if ratio > u128::from(u32::MAX) {
        Ok(u32::MAX)
    } else {
        Ok(ratio as u32)
    }
}

pub fn compute_backoff_cooldown(policy: &QuotaPolicy, backoff_round: u32) -> u32 {
    if backoff_round <= 1 {
        return policy
            .initial_cooldown_cycles
            .min(policy.max_cooldown_cycles);
    }
    let mut cooldown = u64::from(policy.initial_cooldown_cycles);
    let max_cooldown = u64::from(policy.max_cooldown_cycles);
    let multiplier = u64::from(policy.cooldown_backoff_multiplier);
    let mut round = 1u32;
    while round < backoff_round && cooldown < max_cooldown {
        cooldown = cooldown.saturating_mul(multiplier).min(max_cooldown);
        round += 1;
    }
    cooldown.min(max_cooldown) as u32
}

pub fn compute_snapshot_fingerprint(snapshot: &QuotaAuditSnapshot) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash = fnv1a_bytes(hash, snapshot.extension_id.as_bytes());
    hash = fnv1a_bytes(hash, &[snapshot.state.code()]);
    hash = fnv1a_u64(hash, snapshot.total_cycles);
    hash = fnv1a_u64(hash, snapshot.over_budget_cycles);
    hash = fnv1a_u32(hash, snapshot.consecutive_over_budget);
    hash = fnv1a_u32(hash, snapshot.consecutive_healthy_cycles);
    hash = fnv1a_u64(hash, snapshot.last_cycle_elapsed_ns);
    hash = fnv1a_u64(hash, snapshot.last_cycle_period_ns);
    hash = fnv1a_u32(hash, snapshot.last_cycle_ratio_bps);
    hash = fnv1a_u32(hash, snapshot.peak_cycle_ratio_bps);
    hash = fnv1a_u32(hash, snapshot.bypass_enter_count);
    hash = fnv1a_u32(hash, snapshot.backoff_round);
    hash = fnv1a_u32(hash, snapshot.cooldown_remaining);
    hash = fnv1a_bytes(hash, &snapshot.smooth_bypass_gain_permille.to_le_bytes());
    hash = fnv1a_u32(hash, snapshot.recovery_ramp_elapsed_frames);
    hash = fnv1a_u32(hash, snapshot.isolate_count);
    hash = fnv1a_u64(hash, snapshot.used_memory_bytes);
    hash = fnv1a_u64(hash, snapshot.peak_memory_bytes);
    hash = fnv1a_u64(hash, snapshot.max_memory_bytes);
    hash = fnv1a_u32(hash, snapshot.active_handles);
    hash = fnv1a_u32(hash, snapshot.peak_handles);
    hash = fnv1a_u32(hash, snapshot.max_handles);
    hash = fnv1a_u64(hash, snapshot.rejected_memory_requests);
    hash = fnv1a_u64(hash, snapshot.rejected_handle_requests);
    hash = fnv1a_u64(hash, snapshot.active_allocation_ids.len() as u64);
    for id in &snapshot.active_allocation_ids {
        hash = fnv1a_u64(hash, *id);
    }
    hash = fnv1a_u64(hash, snapshot.active_handle_ids.len() as u64);
    for id in &snapshot.active_handle_ids {
        hash = fnv1a_u64(hash, *id);
    }
    hash
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn append_u64_slice(out: &mut String, values: &[u64]) {
    for (idx, value) in values.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&value.to_string());
    }
}
