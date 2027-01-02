use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardMode {
    StrictZeroAlloc,
    AuditOnly,
    Disabled,
}

impl GuardMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StrictZeroAlloc => "严格零分配拦截",
            Self::AuditOnly => "仅审计记录",
            Self::Disabled => "已禁用",
        }
    }

    pub fn blocks_allocation(&self) -> bool {
        matches!(self, Self::StrictZeroAlloc)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AllocOpKind {
    Alloc,
    Dealloc,
    Realloc,
    AllocZeroed,
}

impl AllocOpKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Alloc => "堆内存分配",
            Self::Dealloc => "堆内存释放",
            Self::Realloc => "堆内存重分配",
            Self::AllocZeroed => "零初始化分配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertSeverity {
    Nominal,
    Notice,
    Warning,
    Critical,
    Emergency,
}

impl AlertSeverity {
    pub fn level_code(&self) -> u8 {
        match self {
            Self::Nominal => 0,
            Self::Notice => 1,
            Self::Warning => 2,
            Self::Critical => 3,
            Self::Emergency => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::Notice => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
            Self::Emergency => "紧急",
        }
    }

    pub fn escalate_one(self) -> Self {
        match self {
            Self::Nominal => Self::Notice,
            Self::Notice => Self::Warning,
            Self::Warning => Self::Critical,
            Self::Critical => Self::Emergency,
            Self::Emergency => Self::Emergency,
        }
    }

    pub fn requires_audio_mute(&self) -> bool {
        matches!(self, Self::Emergency)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CallbackPhase {
    InputCapture,
    DspGraph,
    PluginHost,
    MixingBus,
    OutputCommit,
    MeterDispatch,
}

impl CallbackPhase {
    pub fn all() -> [Self; 6] {
        [
            Self::InputCapture,
            Self::DspGraph,
            Self::PluginHost,
            Self::MixingBus,
            Self::OutputCommit,
            Self::MeterDispatch,
        ]
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InputCapture => "输入采集",
            Self::DspGraph => "信号处理图",
            Self::PluginHost => "插件宿主",
            Self::MixingBus => "混音总线",
            Self::OutputCommit => "输出提交",
            Self::MeterDispatch => "电平计量派发",
        }
    }

    pub fn default_share_bps(&self) -> u32 {
        match self {
            Self::InputCapture => 800,
            Self::DspGraph => 3200,
            Self::PluginHost => 3000,
            Self::MixingBus => 1600,
            Self::OutputCommit => 900,
            Self::MeterDispatch => 500,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidBufferFrames { buffer_frames: u32 },
    InvalidUsableRatio { ratio_bps: u32 },
    InvalidPhaseShareSum { sum_bps: u32 },
    InvalidThresholdOrder,
    InvalidThreadId,
    ThreadNotRegistered { thread_id: u64 },
    InvalidWindowSize { window_size: usize },
    InvalidConsecutiveLimit { limit: u32 },
    InvalidMaxEventRecords { max_records: usize },
    DuplicateEventId { event_id: u64 },
    InvalidByteCount,
    InvalidAlignment { align: usize },
    CallbackNotActive { callback_seq: u64 },
    CapacityExhausted { max_entries: usize },
    ArithmeticOverflow,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效: {sample_rate_hz} Hz，必须在 8000 至 384000 之间"
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(f, "缓冲帧数无效: {buffer_frames}，必须在 16 至 8192 之间")
            }
            Self::InvalidUsableRatio { ratio_bps } => {
                write!(
                    f,
                    "可用预算比例无效: {ratio_bps} bps，必须在 1000 至 10000 之间"
                )
            }
            Self::InvalidPhaseShareSum { sum_bps } => {
                write!(
                    f,
                    "阶段预算占比总和无效: {sum_bps} bps，必须不超过 10000 且大于 0"
                )
            }
            Self::InvalidThresholdOrder => {
                write!(
                    f,
                    "告警阈值顺序无效，必须满足 0 < 提示 < 警告 < 严重 <= 紧急 <= 10000"
                )
            }
            Self::InvalidThreadId => write!(f, "线程编号无效，不能为 0"),
            Self::ThreadNotRegistered { thread_id } => {
                write!(f, "实时音频线程未注册: {thread_id}")
            }
            Self::InvalidWindowSize { window_size } => {
                write!(f, "滑动窗口大小无效: {window_size}，必须在 1 至 4096 之间")
            }
            Self::InvalidConsecutiveLimit { limit } => {
                write!(f, "连续超限升级阈值无效: {limit}，必须在 1 至 64 之间")
            }
            Self::InvalidMaxEventRecords { max_records } => {
                write!(f, "最大事件记录数无效: {max_records}，必须至少为 1")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "检测到重复的分配事件编号: {event_id}")
            }
            Self::InvalidByteCount => write!(f, "申请字节数无效，不能为 0"),
            Self::InvalidAlignment { align } => {
                write!(f, "内存对齐值无效: {align}，必须为 2 的幂")
            }
            Self::CallbackNotActive { callback_seq } => {
                write!(f, "回调序号不存在或未处于活跃状态: {callback_seq}")
            }
            Self::CapacityExhausted { max_entries } => {
                write!(f, "分配事件记录已达上限: {max_entries}")
            }
            Self::ArithmeticOverflow => write!(f, "预算时间计算发生整数溢出"),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetPolicy {
    sample_rate_hz: u32,
    buffer_frames: u32,
    usable_ratio_bps: u32,
    notice_bps: u32,
    warning_bps: u32,
    critical_bps: u32,
    emergency_bps: u32,
    consecutive_overrun_escalation: u32,
    rolling_window_size: usize,
    max_event_records: usize,
    guard_mode: GuardMode,
    phase_shares_bps: BTreeMap<CallbackPhase, u32>,
}

impl BudgetPolicy {
    pub fn default_low_latency(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, SpecError> {
        let mut phase_shares_bps = BTreeMap::new();
        for phase in CallbackPhase::all() {
            phase_shares_bps.insert(phase, phase.default_share_bps());
        }
        let policy = Self {
            sample_rate_hz,
            buffer_frames,
            usable_ratio_bps: 8000,
            notice_bps: 6000,
            warning_bps: 8000,
            critical_bps: 9500,
            emergency_bps: 10000,
            consecutive_overrun_escalation: 3,
            rolling_window_size: 32,
            max_event_records: 256,
            guard_mode: GuardMode::StrictZeroAlloc,
            phase_shares_bps,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    pub fn usable_ratio_bps(&self) -> u32 {
        self.usable_ratio_bps
    }

    pub fn guard_mode(&self) -> GuardMode {
        self.guard_mode
    }

    pub fn consecutive_overrun_escalation(&self) -> u32 {
        self.consecutive_overrun_escalation
    }

    pub fn rolling_window_size(&self) -> usize {
        self.rolling_window_size
    }

    pub fn max_event_records(&self) -> usize {
        self.max_event_records
    }

    pub fn set_guard_mode(&mut self, mode: GuardMode) {
        self.guard_mode = mode;
    }

    pub fn set_usable_ratio_bps(&mut self, ratio_bps: u32) -> Result<(), SpecError> {
        if !(1000..=10000).contains(&ratio_bps) {
            return Err(SpecError::InvalidUsableRatio { ratio_bps });
        }
        self.usable_ratio_bps = ratio_bps;
        Ok(())
    }

    pub fn set_thresholds_bps(
        &mut self,
        notice: u32,
        warning: u32,
        critical: u32,
        emergency: u32,
    ) -> Result<(), SpecError> {
        if !(0 < notice
            && notice < warning
            && warning < critical
            && critical <= emergency
            && emergency <= 10000)
        {
            return Err(SpecError::InvalidThresholdOrder);
        }
        self.notice_bps = notice;
        self.warning_bps = warning;
        self.critical_bps = critical;
        self.emergency_bps = emergency;
        Ok(())
    }

    pub fn set_phase_share_bps(
        &mut self,
        phase: CallbackPhase,
        share_bps: u32,
    ) -> Result<(), SpecError> {
        let mut candidate = self.phase_shares_bps.clone();
        candidate.insert(phase, share_bps);
        let sum_bps = sum_phase_shares(&candidate)?;
        if sum_bps == 0 || sum_bps > 10000 {
            return Err(SpecError::InvalidPhaseShareSum { sum_bps });
        }
        self.phase_shares_bps = candidate;
        Ok(())
    }

    pub fn set_rolling_window_size(&mut self, window_size: usize) -> Result<(), SpecError> {
        if !(1..=4096).contains(&window_size) {
            return Err(SpecError::InvalidWindowSize { window_size });
        }
        self.rolling_window_size = window_size;
        Ok(())
    }

    pub fn set_consecutive_escalation(&mut self, limit: u32) -> Result<(), SpecError> {
        if !(1..=64).contains(&limit) {
            return Err(SpecError::InvalidConsecutiveLimit { limit });
        }
        self.consecutive_overrun_escalation = limit;
        Ok(())
    }

    pub fn set_max_event_records(&mut self, max_records: usize) -> Result<(), SpecError> {
        if max_records == 0 {
            return Err(SpecError::InvalidMaxEventRecords { max_records });
        }
        self.max_event_records = max_records;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !(8000..=384000).contains(&self.sample_rate_hz) {
            return Err(SpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !(16..=8192).contains(&self.buffer_frames) {
            return Err(SpecError::InvalidBufferFrames {
                buffer_frames: self.buffer_frames,
            });
        }
        if !(1000..=10000).contains(&self.usable_ratio_bps) {
            return Err(SpecError::InvalidUsableRatio {
                ratio_bps: self.usable_ratio_bps,
            });
        }
        if !(0 < self.notice_bps
            && self.notice_bps < self.warning_bps
            && self.warning_bps < self.critical_bps
            && self.critical_bps <= self.emergency_bps
            && self.emergency_bps <= 10000)
        {
            return Err(SpecError::InvalidThresholdOrder);
        }
        if !(1..=64).contains(&self.consecutive_overrun_escalation) {
            return Err(SpecError::InvalidConsecutiveLimit {
                limit: self.consecutive_overrun_escalation,
            });
        }
        if !(1..=4096).contains(&self.rolling_window_size) {
            return Err(SpecError::InvalidWindowSize {
                window_size: self.rolling_window_size,
            });
        }
        if self.max_event_records == 0 {
            return Err(SpecError::InvalidMaxEventRecords {
                max_records: self.max_event_records,
            });
        }
        let sum_bps = sum_phase_shares(&self.phase_shares_bps)?;
        if sum_bps == 0 || sum_bps > 10000 {
            return Err(SpecError::InvalidPhaseShareSum { sum_bps });
        }
        Ok(())
    }

    pub fn period_ns(&self) -> Result<u64, SpecError> {
        let numerator = u128::from(self.buffer_frames)
            .checked_mul(1_000_000_000u128)
            .ok_or(SpecError::ArithmeticOverflow)?;
        let denom = u128::from(self.sample_rate_hz);
        let result = numerator
            .checked_div(denom)
            .ok_or(SpecError::ArithmeticOverflow)?;
        u64::try_from(result).map_err(|_| SpecError::ArithmeticOverflow)
    }

    pub fn usable_budget_ns(&self) -> Result<u64, SpecError> {
        let period = u128::from(self.period_ns()?);
        let result = period
            .checked_mul(u128::from(self.usable_ratio_bps))
            .ok_or(SpecError::ArithmeticOverflow)?
            / 10_000u128;
        u64::try_from(result).map_err(|_| SpecError::ArithmeticOverflow)
    }

    pub fn phase_budget_ns(&self, phase: CallbackPhase) -> Result<u64, SpecError> {
        let share = self.phase_shares_bps.get(&phase).copied().unwrap_or(0);
        let usable = u128::from(self.usable_budget_ns()?);
        let result = usable
            .checked_mul(u128::from(share))
            .ok_or(SpecError::ArithmeticOverflow)?
            / 10_000u128;
        u64::try_from(result).map_err(|_| SpecError::ArithmeticOverflow)
    }

    pub fn classify_utilization(&self, utilization_bps: u32) -> AlertSeverity {
        if utilization_bps >= self.emergency_bps {
            AlertSeverity::Emergency
        } else if utilization_bps >= self.critical_bps {
            AlertSeverity::Critical
        } else if utilization_bps >= self.warning_bps {
            AlertSeverity::Warning
        } else if utilization_bps >= self.notice_bps {
            AlertSeverity::Notice
        } else {
            AlertSeverity::Nominal
        }
    }
}

fn sum_phase_shares(shares: &BTreeMap<CallbackPhase, u32>) -> Result<u32, SpecError> {
    let mut sum = 0u32;
    for value in shares.values() {
        sum = sum
            .checked_add(*value)
            .ok_or(SpecError::ArithmeticOverflow)?;
    }
    Ok(sum)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocEvent {
    pub event_id: u64,
    pub thread_id: u64,
    pub callback_seq: u64,
    pub phase: CallbackPhase,
    pub op: AllocOpKind,
    pub bytes: usize,
    pub align: usize,
    pub blocked: bool,
}

impl AllocEvent {
    pub fn validate(&self) -> Result<(), SpecError> {
        if self.thread_id == 0 {
            return Err(SpecError::InvalidThreadId);
        }
        if self.bytes == 0 {
            return Err(SpecError::InvalidByteCount);
        }
        if self.align == 0 || !self.align.is_power_of_two() {
            return Err(SpecError::InvalidAlignment { align: self.align });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocGuardState {
    registered_rt_threads: BTreeSet<u64>,
    active_callbacks: BTreeMap<u64, u64>,
    next_callback_seq: u64,
    total_violations: u64,
    blocked_violations: u64,
    audit_violations: u64,
    total_bytes_attempted: u64,
    violations_by_phase: BTreeMap<CallbackPhase, u64>,
    violations_by_op: BTreeMap<AllocOpKind, u64>,
    seen_event_ids: BTreeSet<u64>,
    events: Vec<AllocEvent>,
}

impl Default for AllocGuardState {
    fn default() -> Self {
        Self::new()
    }
}

impl AllocGuardState {
    pub fn new() -> Self {
        Self {
            registered_rt_threads: BTreeSet::new(),
            active_callbacks: BTreeMap::new(),
            next_callback_seq: 1,
            total_violations: 0,
            blocked_violations: 0,
            audit_violations: 0,
            total_bytes_attempted: 0,
            violations_by_phase: BTreeMap::new(),
            violations_by_op: BTreeMap::new(),
            seen_event_ids: BTreeSet::new(),
            events: Vec::new(),
        }
    }

    pub fn is_rt_thread(&self, thread_id: u64) -> bool {
        self.registered_rt_threads.contains(&thread_id)
    }

    pub fn active_depth(&self) -> usize {
        self.active_callbacks.len()
    }

    pub fn total_violations(&self) -> u64 {
        self.total_violations
    }

    pub fn blocked_violations(&self) -> u64 {
        self.blocked_violations
    }

    pub fn audit_violations(&self) -> u64 {
        self.audit_violations
    }

    pub fn total_bytes_attempted(&self) -> u64 {
        self.total_bytes_attempted
    }

    pub fn events(&self) -> &[AllocEvent] {
        &self.events
    }

    pub fn violations_for_phase(&self, phase: CallbackPhase) -> u64 {
        self.violations_by_phase.get(&phase).copied().unwrap_or(0)
    }

    pub fn violations_for_op(&self, op: AllocOpKind) -> u64 {
        self.violations_by_op.get(&op).copied().unwrap_or(0)
    }

    pub fn register_rt_thread(&mut self, thread_id: u64) -> Result<(), SpecError> {
        if thread_id == 0 {
            return Err(SpecError::InvalidThreadId);
        }
        self.registered_rt_threads.insert(thread_id);
        Ok(())
    }

    pub fn unregister_rt_thread(&mut self, thread_id: u64) -> bool {
        self.registered_rt_threads.remove(&thread_id)
    }

    pub fn enter_callback(&mut self, thread_id: u64) -> Result<u64, SpecError> {
        if thread_id == 0 {
            return Err(SpecError::InvalidThreadId);
        }
        if !self.registered_rt_threads.contains(&thread_id) {
            return Err(SpecError::ThreadNotRegistered { thread_id });
        }
        let seq = self.next_callback_seq;
        self.next_callback_seq = self
            .next_callback_seq
            .checked_add(1)
            .ok_or(SpecError::ArithmeticOverflow)?;
        self.active_callbacks.insert(seq, thread_id);
        Ok(seq)
    }

    pub fn exit_callback(&mut self, callback_seq: u64, thread_id: u64) -> Result<(), SpecError> {
        match self.active_callbacks.get(&callback_seq).copied() {
            Some(owner) if owner == thread_id => {
                self.active_callbacks.remove(&callback_seq);
                Ok(())
            }
            _ => Err(SpecError::CallbackNotActive { callback_seq }),
        }
    }

    pub fn record_alloc(
        &mut self,
        mode: GuardMode,
        max_records: usize,
        event: AllocEvent,
    ) -> Result<bool, SpecError> {
        event.validate()?;
        if !self.active_callbacks.contains_key(&event.callback_seq) {
            return Err(SpecError::CallbackNotActive {
                callback_seq: event.callback_seq,
            });
        }
        if mode == GuardMode::Disabled {
            return Ok(false);
        }
        if !self.registered_rt_threads.contains(&event.thread_id) {
            return Ok(false);
        }
        if self.seen_event_ids.contains(&event.event_id) {
            return Err(SpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        if self.events.len() >= max_records {
            return Err(SpecError::CapacityExhausted {
                max_entries: max_records,
            });
        }
        let blocked = mode.blocks_allocation();
        let mut stored = event;
        stored.blocked = blocked;
        self.seen_event_ids.insert(stored.event_id);
        self.total_violations = self.total_violations.saturating_add(1);
        if blocked {
            self.blocked_violations = self.blocked_violations.saturating_add(1);
        } else {
            self.audit_violations = self.audit_violations.saturating_add(1);
        }
        let bytes_u64 = u64::try_from(stored.bytes).unwrap_or(u64::MAX);
        self.total_bytes_attempted = self.total_bytes_attempted.saturating_add(bytes_u64);
        let phase_entry = self.violations_by_phase.entry(stored.phase).or_insert(0);
        *phase_entry = phase_entry.saturating_add(1);
        let op_entry = self.violations_by_op.entry(stored.op).or_insert(0);
        *op_entry = op_entry.saturating_add(1);
        self.events.push(stored);
        Ok(blocked)
    }

    pub fn violations_in_callback(&self, callback_seq: u64) -> u64 {
        let mut count = 0u64;
        for event in &self.events {
            if event.callback_seq == callback_seq {
                count = count.saturating_add(1);
            }
        }
        count
    }

    pub fn reset_stats(&mut self) {
        self.total_violations = 0;
        self.blocked_violations = 0;
        self.audit_violations = 0;
        self.total_bytes_attempted = 0;
        self.violations_by_phase.clear();
        self.violations_by_op.clear();
        self.seen_event_ids.clear();
        self.events.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseTiming {
    pub phase: CallbackPhase,
    pub elapsed_ns: u64,
    pub budget_ns: u64,
    pub utilization_bps: u32,
    pub overrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackReport {
    pub callback_seq: u64,
    pub thread_id: u64,
    pub period_ns: u64,
    pub usable_budget_ns: u64,
    pub total_elapsed_ns: u64,
    pub utilization_bps: u32,
    pub base_severity: AlertSeverity,
    pub effective_severity: AlertSeverity,
    pub escalated: bool,
    pub alloc_violations_in_callback: u64,
    pub phase_timings: BTreeMap<CallbackPhase, PhaseTiming>,
    pub alert_message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertRecord {
    pub callback_seq: u64,
    pub severity: AlertSeverity,
    pub utilization_bps: u32,
    pub alloc_violations: u64,
    pub escalated: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSummary {
    pub total_callbacks: u64,
    pub total_overruns: u64,
    pub consecutive_overruns: u32,
    pub max_consecutive_overruns: u32,
    pub peak_utilization_bps: u32,
    pub rolling_avg_utilization_bps: u32,
    pub total_alloc_violations: u64,
    pub blocked_alloc_violations: u64,
    pub severity_counts: BTreeMap<AlertSeverity, u64>,
    pub phase_peak_ns: BTreeMap<CallbackPhase, u64>,
    pub highest_severity: AlertSeverity,
}

impl MonitorSummary {
    pub fn is_healthy(&self) -> bool {
        self.total_alloc_violations == 0
            && self.highest_severity < AlertSeverity::Warning
            && self.consecutive_overruns == 0
    }
}

#[derive(Debug, Clone)]
pub struct RtGuardMonitor {
    policy: BudgetPolicy,
    guard_state: AllocGuardState,
    total_callbacks: u64,
    total_overruns: u64,
    consecutive_overruns: u32,
    max_consecutive_overruns: u32,
    peak_utilization_bps: u32,
    highest_severity: AlertSeverity,
    rolling_utilizations: VecDeque<u32>,
    severity_counts: BTreeMap<AlertSeverity, u64>,
    phase_peak_ns: BTreeMap<CallbackPhase, u64>,
    alerts: Vec<AlertRecord>,
}

impl RtGuardMonitor {
    pub fn new(policy: BudgetPolicy) -> Result<Self, SpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            guard_state: AllocGuardState::new(),
            total_callbacks: 0,
            total_overruns: 0,
            consecutive_overruns: 0,
            max_consecutive_overruns: 0,
            peak_utilization_bps: 0,
            highest_severity: AlertSeverity::Nominal,
            rolling_utilizations: VecDeque::new(),
            severity_counts: BTreeMap::new(),
            phase_peak_ns: BTreeMap::new(),
            alerts: Vec::new(),
        })
    }

    pub fn policy(&self) -> &BudgetPolicy {
        &self.policy
    }

    pub fn policy_mut(&mut self) -> &mut BudgetPolicy {
        &mut self.policy
    }

    pub fn guard_state(&self) -> &AllocGuardState {
        &self.guard_state
    }

    pub fn alerts(&self) -> &[AlertRecord] {
        &self.alerts
    }

    pub fn register_rt_thread(&mut self, thread_id: u64) -> Result<(), SpecError> {
        self.guard_state.register_rt_thread(thread_id)
    }

    pub fn unregister_rt_thread(&mut self, thread_id: u64) -> bool {
        self.guard_state.unregister_rt_thread(thread_id)
    }

    pub fn begin_callback(&mut self, thread_id: u64) -> Result<u64, SpecError> {
        self.guard_state.enter_callback(thread_id)
    }

    pub fn record_alloc_attempt(&mut self, event: AllocEvent) -> Result<bool, SpecError> {
        self.guard_state.record_alloc(
            self.policy.guard_mode(),
            self.policy.max_event_records(),
            event,
        )
    }

    pub fn end_callback(
        &mut self,
        callback_seq: u64,
        thread_id: u64,
        phase_durations_ns: &BTreeMap<CallbackPhase, u64>,
    ) -> Result<CallbackReport, SpecError> {
        self.guard_state.exit_callback(callback_seq, thread_id)?;
        let period_ns = self.policy.period_ns()?;
        let usable_budget_ns = self.policy.usable_budget_ns()?;

        let mut total_elapsed_ns = 0u64;
        let mut phase_timings = BTreeMap::new();
        for (phase, elapsed_ns) in phase_durations_ns {
            total_elapsed_ns = total_elapsed_ns.saturating_add(*elapsed_ns);
            let budget_ns = self.policy.phase_budget_ns(*phase)?;
            let utilization_bps = compute_bps(*elapsed_ns, budget_ns);
            let overrun = budget_ns > 0 && *elapsed_ns > budget_ns;
            let peak_entry = self.phase_peak_ns.entry(*phase).or_insert(0);
            if *elapsed_ns > *peak_entry {
                *peak_entry = *elapsed_ns;
            }
            phase_timings.insert(
                *phase,
                PhaseTiming {
                    phase: *phase,
                    elapsed_ns: *elapsed_ns,
                    budget_ns,
                    utilization_bps,
                    overrun,
                },
            );
        }

        let utilization_bps = compute_bps(total_elapsed_ns, usable_budget_ns);
        let base_severity = self.policy.classify_utilization(utilization_bps);
        let alloc_violations_in_callback = self.guard_state.violations_in_callback(callback_seq);

        let is_overrun = base_severity >= AlertSeverity::Warning;
        if is_overrun {
            self.total_overruns = self.total_overruns.saturating_add(1);
            self.consecutive_overruns = self.consecutive_overruns.saturating_add(1);
            if self.consecutive_overruns > self.max_consecutive_overruns {
                self.max_consecutive_overruns = self.consecutive_overruns;
            }
        } else {
            self.consecutive_overruns = 0;
        }

        let mut effective_severity = base_severity;
        let mut escalated = false;
        if self.consecutive_overruns >= self.policy.consecutive_overrun_escalation() {
            let next = effective_severity.escalate_one();
            if next > effective_severity {
                effective_severity = next;
                escalated = true;
            }
        }
        if alloc_violations_in_callback > 0 && effective_severity < AlertSeverity::Critical {
            effective_severity = AlertSeverity::Critical;
            escalated = true;
        }

        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if utilization_bps > self.peak_utilization_bps {
            self.peak_utilization_bps = utilization_bps;
        }
        if effective_severity > self.highest_severity {
            self.highest_severity = effective_severity;
        }

        self.rolling_utilizations.push_back(utilization_bps);
        while self.rolling_utilizations.len() > self.policy.rolling_window_size() {
            self.rolling_utilizations.pop_front();
        }

        let sev_entry = self.severity_counts.entry(effective_severity).or_insert(0);
        *sev_entry = sev_entry.saturating_add(1);

        let alert_message_zh = format_alert_message(
            effective_severity,
            utilization_bps,
            alloc_violations_in_callback,
            escalated,
        );

        if effective_severity >= AlertSeverity::Notice {
            self.alerts.push(AlertRecord {
                callback_seq,
                severity: effective_severity,
                utilization_bps,
                alloc_violations: alloc_violations_in_callback,
                escalated,
                reason_zh: alert_message_zh.clone(),
            });
        }

        Ok(CallbackReport {
            callback_seq,
            thread_id,
            period_ns,
            usable_budget_ns,
            total_elapsed_ns,
            utilization_bps,
            base_severity,
            effective_severity,
            escalated,
            alloc_violations_in_callback,
            phase_timings,
            alert_message_zh,
        })
    }

    pub fn summary(&self) -> MonitorSummary {
        let rolling_avg_utilization_bps = if self.rolling_utilizations.is_empty() {
            0
        } else {
            let mut sum = 0u128;
            for value in &self.rolling_utilizations {
                sum += u128::from(*value);
            }
            let avg = sum / (self.rolling_utilizations.len() as u128);
            u32::try_from(avg).unwrap_or(u32::MAX)
        };

        MonitorSummary {
            total_callbacks: self.total_callbacks,
            total_overruns: self.total_overruns,
            consecutive_overruns: self.consecutive_overruns,
            max_consecutive_overruns: self.max_consecutive_overruns,
            peak_utilization_bps: self.peak_utilization_bps,
            rolling_avg_utilization_bps,
            total_alloc_violations: self.guard_state.total_violations(),
            blocked_alloc_violations: self.guard_state.blocked_violations(),
            severity_counts: self.severity_counts.clone(),
            phase_peak_ns: self.phase_peak_ns.clone(),
            highest_severity: self.highest_severity,
        }
    }

    pub fn reset_metrics(&mut self) {
        self.guard_state.reset_stats();
        self.total_callbacks = 0;
        self.total_overruns = 0;
        self.consecutive_overruns = 0;
        self.max_consecutive_overruns = 0;
        self.peak_utilization_bps = 0;
        self.highest_severity = AlertSeverity::Nominal;
        self.rolling_utilizations.clear();
        self.severity_counts.clear();
        self.phase_peak_ns.clear();
        self.alerts.clear();
    }
}

fn compute_bps(elapsed_ns: u64, budget_ns: u64) -> u32 {
    if budget_ns == 0 {
        if elapsed_ns == 0 {
            return 0;
        }
        return u32::MAX;
    }
    let scaled = u128::from(elapsed_ns).saturating_mul(10_000u128) / u128::from(budget_ns);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

fn format_alert_message(
    severity: AlertSeverity,
    utilization_bps: u32,
    alloc_violations: u64,
    escalated: bool,
) -> String {
    let escalation_note = if escalated {
        "（已触发升级）"
    } else {
        ""
    };
    if alloc_violations > 0 {
        format!(
            "实时回调告警[{}]{}：预算占用 {} bps，检测到 {} 次堆分配违规",
            severity.label_zh(),
            escalation_note,
            utilization_bps,
            alloc_violations
        )
    } else {
        format!(
            "实时回调状态[{}]{}：预算占用 {} bps",
            severity.label_zh(),
            escalation_note,
            utilization_bps
        )
    }
}

#[cfg(test)]
mod tests;
