use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FreewheelState {
    Realtime,
    EnteringFreewheel,
    Freewheel,
    ExitingFreewheel,
    Faulted,
}

impl fmt::Display for FreewheelState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Realtime => write!(f, "实时模式"),
            Self::EnteringFreewheel => write!(f, "正在进入自由轮"),
            Self::Freewheel => write!(f, "离线自由轮模式"),
            Self::ExitingFreewheel => write!(f, "正在退出自由轮"),
            Self::Faulted => write!(f, "故障状态"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreewheelEvent {
    RequestEnter,
    ConfirmEntered,
    RequestExit,
    ConfirmExited,
    TransitionTimedOut,
    ReportFatalFault,
    ResetFromFault,
}

impl fmt::Display for FreewheelEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RequestEnter => write!(f, "请求进入自由轮"),
            Self::ConfirmEntered => write!(f, "确认已进入自由轮"),
            Self::RequestExit => write!(f, "请求退出自由轮"),
            Self::ConfirmExited => write!(f, "确认已退出自由轮"),
            Self::TransitionTimedOut => write!(f, "模式切换超时"),
            Self::ReportFatalFault => write!(f, "上报严重故障"),
            Self::ResetFromFault => write!(f, "从故障状态恢复"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreewheelError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    InvalidWindowCapacity {
        capacity: usize,
    },
    InvalidThresholdOrder,
    InvalidTransition {
        from: FreewheelState,
        event: FreewheelEvent,
    },
    EmptyPortName,
    InvalidPortTag {
        tag: String,
    },
    CounterOverflow,
    InvalidCycleRegression {
        last: u64,
        current: u64,
    },
}

impl fmt::Display for FreewheelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{sample_rate_hz} Hz，必须在 8000 至 384000 Hz 之间"
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(
                    f,
                    "缓冲帧数无效：{buffer_frames}，必须在 16 至 8192 之间且为 2 的幂"
                )
            }
            Self::InvalidWindowCapacity { capacity } => {
                write!(
                    f,
                    "滑动统计窗口容量无效：{capacity}，必须大于 0 且不超过 4096"
                )
            }
            Self::InvalidThresholdOrder => {
                write!(
                    f,
                    "周期预算阈值顺序无效：告警比例必须大于 0 且小于严重比例，且严重比例不超过 10000 基点"
                )
            }
            Self::InvalidTransition { from, event } => {
                write!(f, "非法的状态切换：无法在「{from}」下处理事件「{event}」")
            }
            Self::EmptyPortName => write!(f, "JACK 端口名称不能为空"),
            Self::InvalidPortTag { tag } => {
                write!(
                    f,
                    "JACK 端口名称非法：「{tag}」，不能包含空白或冒号以外的控制字符"
                )
            }
            Self::CounterOverflow => write!(f, "累计统计计数器发生溢出"),
            Self::InvalidCycleRegression { last, current } => {
                write!(f, "周期序号发生回退：上次为 {last}，当前为 {current}")
            }
        }
    }
}

impl std::error::Error for FreewheelError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleVerdict {
    WithinBudget,
    Warning,
    Critical,
    TimedOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JackPeriodBudget {
    sample_rate_hz: u32,
    buffer_frames: u32,
    nominal_period_us: u64,
    warn_ratio_bps: u16,
    critical_ratio_bps: u16,
    hard_deadline_us: u64,
}

impl JackPeriodBudget {
    pub fn new(
        sample_rate_hz: u32,
        buffer_frames: u32,
        warn_ratio_bps: u16,
        critical_ratio_bps: u16,
    ) -> Result<Self, FreewheelError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(FreewheelError::InvalidSampleRate { sample_rate_hz });
        }
        if !(16..=8_192).contains(&buffer_frames) || !buffer_frames.is_power_of_two() {
            return Err(FreewheelError::InvalidBufferFrames { buffer_frames });
        }
        if warn_ratio_bps == 0
            || warn_ratio_bps >= critical_ratio_bps
            || critical_ratio_bps > 10_000
        {
            return Err(FreewheelError::InvalidThresholdOrder);
        }
        let nominal_period_us = (u64::from(buffer_frames) * 1_000_000) / u64::from(sample_rate_hz);
        let hard_deadline_us = nominal_period_us.max(1);
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
            nominal_period_us: hard_deadline_us,
            warn_ratio_bps,
            critical_ratio_bps,
            hard_deadline_us,
        })
    }

    pub fn from_stream(sample_rate_hz: u32, buffer_frames: u32) -> Result<Self, FreewheelError> {
        Self::new(sample_rate_hz, buffer_frames, 7_000, 9_000)
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn buffer_frames(&self) -> u32 {
        self.buffer_frames
    }

    pub fn nominal_period_us(&self) -> u64 {
        self.nominal_period_us
    }

    pub fn warn_threshold_us(&self) -> u64 {
        (self.nominal_period_us * u64::from(self.warn_ratio_bps)) / 10_000
    }

    pub fn critical_threshold_us(&self) -> u64 {
        (self.nominal_period_us * u64::from(self.critical_ratio_bps)) / 10_000
    }

    pub fn hard_deadline_us(&self) -> u64 {
        self.hard_deadline_us
    }

    pub fn load_bps(&self, elapsed_us: u64) -> u32 {
        let scaled = u128::from(elapsed_us) * 10_000u128 / u128::from(self.nominal_period_us);
        scaled.min(u128::from(u32::MAX)) as u32
    }

    pub fn evaluate_cycle(&self, elapsed_us: u64) -> CycleVerdict {
        if elapsed_us > self.hard_deadline_us {
            CycleVerdict::TimedOut
        } else if elapsed_us >= self.critical_threshold_us() {
            CycleVerdict::Critical
        } else if elapsed_us >= self.warn_threshold_us() {
            CycleVerdict::Warning
        } else {
            CycleVerdict::WithinBudget
        }
    }
}

#[derive(Debug, Clone)]
pub struct FreewheelStateMachine {
    state: FreewheelState,
    transition_count: u64,
    fault_count: u64,
    pending_since_cycle: Option<u64>,
    max_transition_cycles: u64,
    active_ports: BTreeSet<String>,
}

impl FreewheelStateMachine {
    pub fn new(max_transition_cycles: u64) -> Self {
        Self {
            state: FreewheelState::Realtime,
            transition_count: 0,
            fault_count: 0,
            pending_since_cycle: None,
            max_transition_cycles: max_transition_cycles.max(1),
            active_ports: BTreeSet::new(),
        }
    }

    pub fn state(&self) -> FreewheelState {
        self.state
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn fault_count(&self) -> u64 {
        self.fault_count
    }

    pub fn is_realtime(&self) -> bool {
        self.state == FreewheelState::Realtime
    }

    pub fn is_freewheel(&self) -> bool {
        self.state == FreewheelState::Freewheel
    }

    pub fn register_port(&mut self, name: &str) -> Result<bool, FreewheelError> {
        if name.is_empty() {
            return Err(FreewheelError::EmptyPortName);
        }
        if name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
            return Err(FreewheelError::InvalidPortTag {
                tag: name.to_string(),
            });
        }
        Ok(self.active_ports.insert(name.to_string()))
    }

    pub fn active_port_count(&self) -> usize {
        self.active_ports.len()
    }

    pub fn apply(
        &mut self,
        event: FreewheelEvent,
        cycle_index: u64,
    ) -> Result<FreewheelState, FreewheelError> {
        let next = match (self.state, event) {
            (FreewheelState::Realtime, FreewheelEvent::RequestEnter) => {
                self.pending_since_cycle = Some(cycle_index);
                FreewheelState::EnteringFreewheel
            }
            (FreewheelState::EnteringFreewheel, FreewheelEvent::ConfirmEntered) => {
                self.pending_since_cycle = None;
                FreewheelState::Freewheel
            }
            (FreewheelState::Freewheel, FreewheelEvent::RequestExit) => {
                self.pending_since_cycle = Some(cycle_index);
                FreewheelState::ExitingFreewheel
            }
            (FreewheelState::ExitingFreewheel, FreewheelEvent::ConfirmExited) => {
                self.pending_since_cycle = None;
                FreewheelState::Realtime
            }
            (FreewheelState::EnteringFreewheel, FreewheelEvent::TransitionTimedOut)
            | (FreewheelState::ExitingFreewheel, FreewheelEvent::TransitionTimedOut) => {
                self.pending_since_cycle = None;
                self.fault_count = self
                    .fault_count
                    .checked_add(1)
                    .ok_or(FreewheelError::CounterOverflow)?;
                FreewheelState::Faulted
            }
            (_, FreewheelEvent::ReportFatalFault) => {
                self.pending_since_cycle = None;
                self.fault_count = self
                    .fault_count
                    .checked_add(1)
                    .ok_or(FreewheelError::CounterOverflow)?;
                FreewheelState::Faulted
            }
            (FreewheelState::Faulted, FreewheelEvent::ResetFromFault) => {
                self.pending_since_cycle = None;
                FreewheelState::Realtime
            }
            (from, evt) => {
                return Err(FreewheelError::InvalidTransition { from, event: evt });
            }
        };

        self.transition_count = self
            .transition_count
            .checked_add(1)
            .ok_or(FreewheelError::CounterOverflow)?;
        self.state = next;
        Ok(next)
    }

    pub fn check_transition_timeout(&mut self, current_cycle: u64) -> Result<bool, FreewheelError> {
        if let Some(started) = self.pending_since_cycle
            && current_cycle.saturating_sub(started) > self.max_transition_cycles
        {
            self.apply(FreewheelEvent::TransitionTimedOut, current_cycle)?;
            return Ok(true);
        }
        Ok(false)
    }
}

#[derive(Debug, Clone)]
pub struct DspLoadWindow {
    capacity: usize,
    samples_bps: VecDeque<u32>,
    spike_threshold_bps: u32,
    spike_count: u64,
    total_samples: u64,
}

impl DspLoadWindow {
    pub fn new(capacity: usize, spike_threshold_bps: u32) -> Result<Self, FreewheelError> {
        if capacity == 0 || capacity > 4_096 {
            return Err(FreewheelError::InvalidWindowCapacity { capacity });
        }
        Ok(Self {
            capacity,
            samples_bps: VecDeque::with_capacity(capacity),
            spike_threshold_bps,
            spike_count: 0,
            total_samples: 0,
        })
    }

    pub fn record_load_bps(&mut self, load_bps: u32) -> bool {
        if self.samples_bps.len() == self.capacity {
            self.samples_bps.pop_front();
        }
        self.samples_bps.push_back(load_bps);
        self.total_samples = self.total_samples.saturating_add(1);
        let is_spike = load_bps >= self.spike_threshold_bps;
        if is_spike {
            self.spike_count = self.spike_count.saturating_add(1);
        }
        is_spike
    }

    pub fn len(&self) -> usize {
        self.samples_bps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples_bps.is_empty()
    }

    pub fn min_bps(&self) -> Option<u32> {
        self.samples_bps.iter().copied().min()
    }

    pub fn max_bps(&self) -> Option<u32> {
        self.samples_bps.iter().copied().max()
    }

    pub fn avg_bps(&self) -> Option<u32> {
        if self.samples_bps.is_empty() {
            return None;
        }
        let sum: u128 = self.samples_bps.iter().map(|v| u128::from(*v)).sum();
        Some((sum / self.samples_bps.len() as u128) as u32)
    }

    pub fn percentile_bps(&self, percentile: u8) -> Option<u32> {
        if self.samples_bps.is_empty() {
            return None;
        }
        let clamped = percentile.min(100) as usize;
        let mut sorted: Vec<u32> = self.samples_bps.iter().copied().collect();
        sorted.sort_unstable();
        let idx = ((sorted.len() - 1) * clamped) / 100;
        sorted.get(idx).copied()
    }

    pub fn spike_count(&self) -> u64 {
        self.spike_count
    }

    pub fn total_samples(&self) -> u64 {
        self.total_samples
    }

    pub fn reset(&mut self) {
        self.samples_bps.clear();
        self.spike_count = 0;
        self.total_samples = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunKind {
    Underrun,
    Overrun,
    CallbackTimeout,
    DriverDelay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunSeverity {
    Minor,
    Moderate,
    Severe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XRunSample {
    pub cycle_index: u64,
    pub delay_us: u64,
    pub kind: XRunKind,
    pub severity: XRunSeverity,
}

#[derive(Debug, Clone)]
pub struct XRunStatistics {
    total_events: u64,
    cumulative_delay_us: u64,
    peak_delay_us: u64,
    suppressed_in_freewheel: u64,
    by_kind: BTreeMap<XRunKind, u64>,
    recent_samples: VecDeque<XRunSample>,
    max_recent_samples: usize,
}

impl XRunStatistics {
    pub fn new(max_recent_samples: usize) -> Result<Self, FreewheelError> {
        if max_recent_samples == 0 || max_recent_samples > 4_096 {
            return Err(FreewheelError::InvalidWindowCapacity {
                capacity: max_recent_samples,
            });
        }
        Ok(Self {
            total_events: 0,
            cumulative_delay_us: 0,
            peak_delay_us: 0,
            suppressed_in_freewheel: 0,
            by_kind: BTreeMap::new(),
            recent_samples: VecDeque::with_capacity(max_recent_samples),
            max_recent_samples,
        })
    }

    pub fn classify_severity(delay_us: u64, nominal_period_us: u64) -> XRunSeverity {
        let base = nominal_period_us.max(1);
        if delay_us >= base.saturating_mul(2) {
            XRunSeverity::Severe
        } else if delay_us >= base {
            XRunSeverity::Moderate
        } else {
            XRunSeverity::Minor
        }
    }

    pub fn record(
        &mut self,
        mode: FreewheelState,
        cycle_index: u64,
        delay_us: u64,
        kind: XRunKind,
        nominal_period_us: u64,
    ) -> Result<Option<XRunSample>, FreewheelError> {
        if mode == FreewheelState::Freewheel {
            self.suppressed_in_freewheel = self
                .suppressed_in_freewheel
                .checked_add(1)
                .ok_or(FreewheelError::CounterOverflow)?;
            return Ok(None);
        }

        let severity = Self::classify_severity(delay_us, nominal_period_us);
        let sample = XRunSample {
            cycle_index,
            delay_us,
            kind,
            severity,
        };

        self.total_events = self
            .total_events
            .checked_add(1)
            .ok_or(FreewheelError::CounterOverflow)?;
        self.cumulative_delay_us = self
            .cumulative_delay_us
            .checked_add(delay_us)
            .ok_or(FreewheelError::CounterOverflow)?;
        if delay_us > self.peak_delay_us {
            self.peak_delay_us = delay_us;
        }

        let entry = self.by_kind.entry(kind).or_insert(0);
        *entry = entry
            .checked_add(1)
            .ok_or(FreewheelError::CounterOverflow)?;

        if self.recent_samples.len() == self.max_recent_samples {
            self.recent_samples.pop_front();
        }
        self.recent_samples.push_back(sample);
        Ok(Some(sample))
    }

    pub fn total_events(&self) -> u64 {
        self.total_events
    }

    pub fn suppressed_in_freewheel(&self) -> u64 {
        self.suppressed_in_freewheel
    }

    pub fn cumulative_delay_us(&self) -> u64 {
        self.cumulative_delay_us
    }

    pub fn peak_delay_us(&self) -> u64 {
        self.peak_delay_us
    }

    pub fn avg_delay_us(&self) -> Option<u64> {
        if self.total_events == 0 {
            None
        } else {
            Some(self.cumulative_delay_us / self.total_events)
        }
    }

    pub fn count_by_kind(&self, kind: XRunKind) -> u64 {
        self.by_kind.get(&kind).copied().unwrap_or(0)
    }

    pub fn recent_samples(&self) -> &VecDeque<XRunSample> {
        &self.recent_samples
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JackHealthStatus {
    Healthy,
    Degraded,
    Critical,
    OfflineFreewheel,
    Faulted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackMonitorSummary {
    pub state: FreewheelState,
    pub health: JackHealthStatus,
    pub nominal_period_us: u64,
    pub avg_dsp_load_bps: Option<u32>,
    pub p95_dsp_load_bps: Option<u32>,
    pub total_xruns: u64,
    pub suppressed_xruns: u64,
    pub cumulative_xrun_delay_us: u64,
    pub peak_xrun_delay_us: u64,
    pub consecutive_timeouts: u32,
}

#[derive(Debug, Clone)]
pub struct JackRuntimeMonitor {
    state_machine: FreewheelStateMachine,
    budget: JackPeriodBudget,
    dsp_window: DspLoadWindow,
    xrun_stats: XRunStatistics,
    consecutive_timeouts: u32,
    max_consecutive_timeouts: u32,
    last_cycle_index: Option<u64>,
}

impl JackRuntimeMonitor {
    pub fn new(
        budget: JackPeriodBudget,
        window_capacity: usize,
        max_transition_cycles: u64,
        max_consecutive_timeouts: u32,
    ) -> Result<Self, FreewheelError> {
        let dsp_window = DspLoadWindow::new(window_capacity, 9_000)?;
        let xrun_stats = XRunStatistics::new(window_capacity)?;
        Ok(Self {
            state_machine: FreewheelStateMachine::new(max_transition_cycles),
            budget,
            dsp_window,
            xrun_stats,
            consecutive_timeouts: 0,
            max_consecutive_timeouts: max_consecutive_timeouts.max(1),
            last_cycle_index: None,
        })
    }

    pub fn state_machine(&self) -> &FreewheelStateMachine {
        &self.state_machine
    }

    pub fn state_machine_mut(&mut self) -> &mut FreewheelStateMachine {
        &mut self.state_machine
    }

    pub fn budget(&self) -> &JackPeriodBudget {
        &self.budget
    }

    pub fn dsp_window(&self) -> &DspLoadWindow {
        &self.dsp_window
    }

    pub fn xrun_stats(&self) -> &XRunStatistics {
        &self.xrun_stats
    }

    pub fn consecutive_timeouts(&self) -> u32 {
        self.consecutive_timeouts
    }

    pub fn record_cycle(
        &mut self,
        cycle_index: u64,
        elapsed_us: u64,
    ) -> Result<CycleVerdict, FreewheelError> {
        if let Some(last) = self.last_cycle_index
            && cycle_index < last
        {
            return Err(FreewheelError::InvalidCycleRegression {
                last,
                current: cycle_index,
            });
        }
        self.last_cycle_index = Some(cycle_index);

        let load_bps = self.budget.load_bps(elapsed_us);
        self.dsp_window.record_load_bps(load_bps);

        let verdict = self.budget.evaluate_cycle(elapsed_us);
        self.state_machine.check_transition_timeout(cycle_index)?;

        if self.state_machine.is_freewheel() {
            self.consecutive_timeouts = 0;
            return Ok(verdict);
        }

        if verdict == CycleVerdict::TimedOut {
            self.consecutive_timeouts = self.consecutive_timeouts.saturating_add(1);
            let overrun_us = elapsed_us.saturating_sub(self.budget.hard_deadline_us());
            self.xrun_stats.record(
                self.state_machine.state(),
                cycle_index,
                overrun_us,
                XRunKind::CallbackTimeout,
                self.budget.nominal_period_us(),
            )?;
            if self.consecutive_timeouts >= self.max_consecutive_timeouts
                && self.state_machine.state() != FreewheelState::Faulted
            {
                self.state_machine
                    .apply(FreewheelEvent::ReportFatalFault, cycle_index)?;
            }
        } else {
            self.consecutive_timeouts = 0;
        }

        Ok(verdict)
    }

    pub fn record_xrun(
        &mut self,
        cycle_index: u64,
        delay_us: u64,
        kind: XRunKind,
    ) -> Result<Option<XRunSample>, FreewheelError> {
        self.xrun_stats.record(
            self.state_machine.state(),
            cycle_index,
            delay_us,
            kind,
            self.budget.nominal_period_us(),
        )
    }

    pub fn health_status(&self) -> JackHealthStatus {
        match self.state_machine.state() {
            FreewheelState::Faulted => JackHealthStatus::Faulted,
            FreewheelState::Freewheel => JackHealthStatus::OfflineFreewheel,
            _ => {
                let p95 = self.dsp_window.percentile_bps(95).unwrap_or(0);
                if self.consecutive_timeouts >= self.max_consecutive_timeouts || p95 >= 9_500 {
                    JackHealthStatus::Critical
                } else if self.consecutive_timeouts > 0
                    || self.xrun_stats.total_events() > 0
                    || p95 >= 7_000
                {
                    JackHealthStatus::Degraded
                } else {
                    JackHealthStatus::Healthy
                }
            }
        }
    }

    pub fn summary(&self) -> JackMonitorSummary {
        JackMonitorSummary {
            state: self.state_machine.state(),
            health: self.health_status(),
            nominal_period_us: self.budget.nominal_period_us(),
            avg_dsp_load_bps: self.dsp_window.avg_bps(),
            p95_dsp_load_bps: self.dsp_window.percentile_bps(95),
            total_xruns: self.xrun_stats.total_events(),
            suppressed_xruns: self.xrun_stats.suppressed_in_freewheel(),
            cumulative_xrun_delay_us: self.xrun_stats.cumulative_delay_us(),
            peak_xrun_delay_us: self.xrun_stats.peak_delay_us(),
            consecutive_timeouts: self.consecutive_timeouts,
        }
    }
}

#[cfg(test)]
mod tests;
