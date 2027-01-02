use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BLOCK_FRAMES: u32 = 16;
const MAX_BLOCK_FRAMES: u32 = 8_192;
const MAX_CHANNELS: u16 = 64;
const DEFAULT_RESTORE_TIMEOUT_MS: u64 = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallbackMode {
    Realtime,
    FreewheelOffline,
    RestoringRealtime,
}

impl CallbackMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Realtime => "实时回调",
            Self::FreewheelOffline => "自由滚转离线导出",
            Self::RestoringRealtime => "恢复实时回调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FreewheelPhase {
    IdleRealtime,
    PreparingEnter,
    EnteringFreewheel,
    Exporting,
    DrainingTail,
    ExitingFreewheel,
    RestoredRealtime,
    TimedOut,
    Aborted,
    Faulted,
}

impl FreewheelPhase {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::RestoredRealtime | Self::TimedOut | Self::Aborted | Self::Faulted
        )
    }

    pub fn is_active_export(self) -> bool {
        matches!(self, Self::Exporting | Self::DrainingTail)
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match self {
            Self::IdleRealtime => matches!(next, Self::PreparingEnter | Self::Aborted),
            Self::PreparingEnter => matches!(
                next,
                Self::EnteringFreewheel | Self::Aborted | Self::Faulted
            ),
            Self::EnteringFreewheel => matches!(
                next,
                Self::Exporting
                    | Self::ExitingFreewheel
                    | Self::TimedOut
                    | Self::Aborted
                    | Self::Faulted
            ),
            Self::Exporting => matches!(
                next,
                Self::Exporting
                    | Self::DrainingTail
                    | Self::ExitingFreewheel
                    | Self::TimedOut
                    | Self::Aborted
                    | Self::Faulted
            ),
            Self::DrainingTail => matches!(
                next,
                Self::DrainingTail
                    | Self::ExitingFreewheel
                    | Self::TimedOut
                    | Self::Aborted
                    | Self::Faulted
            ),
            Self::ExitingFreewheel => matches!(
                next,
                Self::RestoredRealtime | Self::TimedOut | Self::Aborted | Self::Faulted
            ),
            Self::RestoredRealtime | Self::TimedOut | Self::Aborted | Self::Faulted => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultReason {
    TotalWallTimeout,
    SingleCycleTimeout,
    StallCyclesExceeded,
    CallbackModeMismatch,
    FrameCounterOverflow,
    RestoreTimeout,
    PortTopologyDrift,
    ExternalAbort,
    ClientShutdown,
    InvalidTransition,
}

impl FaultReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TotalWallTimeout => "总导出墙钟超时",
            Self::SingleCycleTimeout => "单周期回调超时",
            Self::StallCyclesExceeded => "连续无推进停滞超限",
            Self::CallbackModeMismatch => "回调模式不匹配",
            Self::FrameCounterOverflow => "渲染帧计数溢出",
            Self::RestoreTimeout => "恢复实时回调超时",
            Self::PortTopologyDrift => "恢复后端口拓扑不一致",
            Self::ExternalAbort => "外部请求中止",
            Self::ClientShutdown => "音频服务客户端关闭",
            Self::InvalidTransition => "非法状态转换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogAction {
    Continue,
    WarnSlowCycle,
    TriggerDrain,
    AbortAndRestore(FaultReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchEventKind {
    RequestedEnter,
    SnapshotSaved,
    CallbackSwitchedToOffline,
    CycleCompleted,
    SlowCycleWarning,
    TailDrainStarted,
    WatchdogTriggered,
    RequestedExit,
    CallbackRestoredToRealtime,
    PortsVerified,
    PartialFlushCompleted,
    SessionFaulted,
    SessionAborted,
    SessionCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwitchEvent {
    pub seq: u64,
    pub wall_ms: u64,
    pub from_phase: FreewheelPhase,
    pub to_phase: FreewheelPhase,
    pub kind: SwitchEventKind,
    pub rendered_frames: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreewheelConfig {
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub total_export_frames: u64,
    pub drain_tail_frames: u64,
    pub max_wall_timeout_ms: u64,
    pub per_cycle_timeout_ms: u64,
    pub restore_timeout_ms: u64,
    pub max_stall_cycles: u32,
    pub target_channel_count: u16,
    pub require_realtime_restore: bool,
    pub allow_partial_flush_on_abort: bool,
}

impl FreewheelConfig {
    pub fn standard_offline(
        sample_rate_hz: u32,
        block_frames: u32,
        total_export_frames: u64,
    ) -> Self {
        Self {
            sample_rate_hz,
            block_frames,
            total_export_frames,
            drain_tail_frames: u64::from(block_frames) * 2,
            max_wall_timeout_ms: 120_000,
            per_cycle_timeout_ms: 2_000,
            restore_timeout_ms: DEFAULT_RESTORE_TIMEOUT_MS,
            max_stall_cycles: 4,
            target_channel_count: 2,
            require_realtime_restore: true,
            allow_partial_flush_on_abort: true,
        }
    }

    pub fn validate(&self) -> Result<(), FreewheelError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(FreewheelError::InvalidConfig(format!(
                "采样率超出允许范围：{}（需在 {}..={} Hz 之间）",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if !(MIN_BLOCK_FRAMES..=MAX_BLOCK_FRAMES).contains(&self.block_frames)
            || !self.block_frames.is_power_of_two()
        {
            return Err(FreewheelError::InvalidConfig(format!(
                "缓冲帧数必须为 {}..={} 之间的二次幂，当前为 {}",
                MIN_BLOCK_FRAMES, MAX_BLOCK_FRAMES, self.block_frames
            )));
        }
        if self.total_export_frames == 0 {
            return Err(FreewheelError::InvalidConfig(
                "目标导出总帧数必须大于 0".to_string(),
            ));
        }
        if self.max_wall_timeout_ms == 0 {
            return Err(FreewheelError::InvalidConfig(
                "总导出墙钟超时阈值必须大于 0 毫秒".to_string(),
            ));
        }
        if self.per_cycle_timeout_ms == 0 || self.per_cycle_timeout_ms > self.max_wall_timeout_ms {
            return Err(FreewheelError::InvalidConfig(format!(
                "单周期超时阈值 {} 毫秒非法（需在 1..={} 毫秒之间）",
                self.per_cycle_timeout_ms, self.max_wall_timeout_ms
            )));
        }
        if self.restore_timeout_ms == 0 {
            return Err(FreewheelError::InvalidConfig(
                "恢复实时回调超时阈值必须大于 0 毫秒".to_string(),
            ));
        }
        if self.max_stall_cycles == 0 {
            return Err(FreewheelError::InvalidConfig(
                "最大连续停滞周期数必须大于 0".to_string(),
            ));
        }
        if self.target_channel_count == 0 || self.target_channel_count > MAX_CHANNELS {
            return Err(FreewheelError::InvalidConfig(format!(
                "目标声道数 {} 非法（需在 1..={} 之间）",
                self.target_channel_count, MAX_CHANNELS
            )));
        }
        if self
            .total_export_frames
            .checked_add(self.drain_tail_frames)
            .is_none()
        {
            return Err(FreewheelError::InvalidConfig(
                "导出帧数与尾音冲刷帧数之和溢出".to_string(),
            ));
        }
        Ok(())
    }

    pub fn slow_cycle_warn_ms(&self) -> u64 {
        let eighty = self.per_cycle_timeout_ms.saturating_mul(4) / 5;
        eighty.max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleSample {
    pub cycle_index: u64,
    pub wall_elapsed_ms: u64,
    pub cycle_duration_ms: u64,
    pub frames_rendered: u32,
    pub xrun_detected: bool,
    pub buffer_underrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogState {
    pub start_wall_ms: u64,
    pub last_wall_ms: u64,
    pub exit_requested_wall_ms: Option<u64>,
    pub consecutive_stall_cycles: u32,
    pub slow_cycle_count: u64,
    pub completed_cycles: u64,
    pub xrun_count: u64,
    pub underrun_count: u64,
    pub max_cycle_duration_ms: u64,
    pub total_rendered_frames: u64,
    pub total_tail_frames_rendered: u64,
    pub last_fault: Option<FaultReason>,
}

impl WatchdogState {
    fn new() -> Self {
        Self {
            start_wall_ms: 0,
            last_wall_ms: 0,
            exit_requested_wall_ms: None,
            consecutive_stall_cycles: 0,
            slow_cycle_count: 0,
            completed_cycles: 0,
            xrun_count: 0,
            underrun_count: 0,
            max_cycle_duration_ms: 0,
            total_rendered_frames: 0,
            total_tail_frames_rendered: 0,
            last_fault: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportSessionReport {
    pub final_phase: FreewheelPhase,
    pub callback_mode: CallbackMode,
    pub total_rendered_frames: u64,
    pub total_tail_frames_rendered: u64,
    pub target_export_frames: u64,
    pub wall_elapsed_ms: u64,
    pub completed_cycles: u64,
    pub slow_cycle_count: u64,
    pub xrun_count: u64,
    pub underrun_count: u64,
    pub max_cycle_duration_ms: u64,
    pub speedup_ratio: f64,
    pub port_count_saved: usize,
    pub partial_flush_performed: bool,
    pub fault_reason: Option<FaultReason>,
    pub event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FreewheelError {
    InvalidConfig(String),
    InvalidTransition {
        from: FreewheelPhase,
        to: FreewheelPhase,
    },
    CallbackModeMismatch {
        expected: CallbackMode,
        observed: CallbackMode,
    },
    NonMonotonicClock {
        previous_ms: u64,
        current_ms: u64,
    },
    EmptyPortSet,
    UnknownPort(String),
    PortSnapshotMismatch(String),
    WatchdogFault(FaultReason),
    SessionAlreadyTerminal(FreewheelPhase),
    MissingPortSnapshot,
}

impl fmt::Display for FreewheelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "自由滚转配置无效：{}", msg),
            Self::InvalidTransition { from, to } => {
                write!(f, "非法状态转换：{:?} -> {:?}", from, to)
            }
            Self::CallbackModeMismatch { expected, observed } => write!(
                f,
                "回调模式不匹配：期望{}，实际{}",
                expected.label_zh(),
                observed.label_zh()
            ),
            Self::NonMonotonicClock {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "墙钟时间非单调递增：前值 {} 毫秒，当前 {} 毫秒",
                previous_ms, current_ms
            ),
            Self::EmptyPortSet => write!(f, "活动端口集合不能为空"),
            Self::UnknownPort(port) => write!(f, "端口快照包含未注册的活动端口：{}", port),
            Self::PortSnapshotMismatch(msg) => write!(f, "端口拓扑恢复校验失败：{}", msg),
            Self::WatchdogFault(reason) => write!(f, "看门狗触发中止：{}", reason.label_zh()),
            Self::SessionAlreadyTerminal(phase) => {
                write!(f, "会话已处于终态 {:?}，拒绝继续操作", phase)
            }
            Self::MissingPortSnapshot => write!(f, "缺少进入自由滚转前保存的端口快照"),
        }
    }
}

impl std::error::Error for FreewheelError {}

#[derive(Debug, Clone)]
pub struct FreewheelExportSession {
    config: FreewheelConfig,
    phase: FreewheelPhase,
    mode: CallbackMode,
    registered_ports: BTreeSet<String>,
    saved_port_snapshot: Option<BTreeMap<String, u16>>,
    watchdog: WatchdogState,
    events: Vec<SwitchEvent>,
    next_seq: u64,
    partial_flush_performed: bool,
}

impl FreewheelExportSession {
    pub fn new(
        config: FreewheelConfig,
        registered_ports: BTreeSet<String>,
    ) -> Result<Self, FreewheelError> {
        config.validate()?;
        if registered_ports.is_empty() {
            return Err(FreewheelError::EmptyPortSet);
        }
        Ok(Self {
            config,
            phase: FreewheelPhase::IdleRealtime,
            mode: CallbackMode::Realtime,
            registered_ports,
            saved_port_snapshot: None,
            watchdog: WatchdogState::new(),
            events: Vec::new(),
            next_seq: 1,
            partial_flush_performed: false,
        })
    }

    pub fn config(&self) -> &FreewheelConfig {
        &self.config
    }

    pub fn phase(&self) -> FreewheelPhase {
        self.phase
    }

    pub fn callback_mode(&self) -> CallbackMode {
        self.mode
    }

    pub fn watchdog(&self) -> &WatchdogState {
        &self.watchdog
    }

    pub fn events(&self) -> &[SwitchEvent] {
        &self.events
    }

    pub fn saved_port_snapshot(&self) -> Option<&BTreeMap<String, u16>> {
        self.saved_port_snapshot.as_ref()
    }

    pub fn begin_prepare(
        &mut self,
        wall_ms: u64,
        port_map: BTreeMap<String, u16>,
    ) -> Result<(), FreewheelError> {
        self.ensure_not_terminal()?;
        self.ensure_monotonic(wall_ms)?;
        if port_map.is_empty() {
            return Err(FreewheelError::EmptyPortSet);
        }
        for name in port_map.keys() {
            if !self.registered_ports.contains(name) {
                return Err(FreewheelError::UnknownPort(name.clone()));
            }
        }
        self.transition_to(
            FreewheelPhase::PreparingEnter,
            wall_ms,
            SwitchEventKind::RequestedEnter,
            "请求进入自由滚转离线导出模式",
        )?;
        self.watchdog.start_wall_ms = wall_ms;
        self.watchdog.last_wall_ms = wall_ms;
        self.saved_port_snapshot = Some(port_map);
        self.record_event(
            wall_ms,
            self.phase,
            self.phase,
            SwitchEventKind::SnapshotSaved,
            "已保存实时端口拓扑快照",
        );
        self.transition_to(
            FreewheelPhase::EnteringFreewheel,
            wall_ms,
            SwitchEventKind::RequestedEnter,
            "等待音频服务确认切换为自由滚转回调",
        )?;
        Ok(())
    }

    pub fn enter_freewheel(
        &mut self,
        wall_ms: u64,
        observed_mode: CallbackMode,
    ) -> Result<(), FreewheelError> {
        self.ensure_not_terminal()?;
        self.ensure_monotonic(wall_ms)?;
        if self.phase != FreewheelPhase::EnteringFreewheel {
            return Err(FreewheelError::InvalidTransition {
                from: self.phase,
                to: FreewheelPhase::Exporting,
            });
        }
        if self.saved_port_snapshot.is_none() {
            return Err(FreewheelError::MissingPortSnapshot);
        }
        if observed_mode != CallbackMode::FreewheelOffline {
            self.watchdog.last_fault = Some(FaultReason::CallbackModeMismatch);
            self.transition_to(
                FreewheelPhase::Faulted,
                wall_ms,
                SwitchEventKind::SessionFaulted,
                "切换阶段观测到非自由滚转回调模式",
            )?;
            return Err(FreewheelError::CallbackModeMismatch {
                expected: CallbackMode::FreewheelOffline,
                observed: observed_mode,
            });
        }
        self.mode = CallbackMode::FreewheelOffline;
        self.watchdog.last_wall_ms = wall_ms;
        self.transition_to(
            FreewheelPhase::Exporting,
            wall_ms,
            SwitchEventKind::CallbackSwitchedToOffline,
            "回调已切换至自由滚转离线渲染",
        )?;
        Ok(())
    }

    pub fn step_cycle(&mut self, sample: CycleSample) -> Result<WatchdogAction, FreewheelError> {
        self.ensure_not_terminal()?;
        if !self.phase.is_active_export() {
            return Err(FreewheelError::InvalidTransition {
                from: self.phase,
                to: self.phase,
            });
        }
        if self.mode != CallbackMode::FreewheelOffline {
            return Err(FreewheelError::CallbackModeMismatch {
                expected: CallbackMode::FreewheelOffline,
                observed: self.mode,
            });
        }
        self.ensure_monotonic(sample.wall_elapsed_ms)?;
        self.watchdog.last_wall_ms = sample.wall_elapsed_ms;
        self.watchdog.completed_cycles = self.watchdog.completed_cycles.saturating_add(1);
        if sample.cycle_duration_ms > self.watchdog.max_cycle_duration_ms {
            self.watchdog.max_cycle_duration_ms = sample.cycle_duration_ms;
        }
        if sample.xrun_detected {
            self.watchdog.xrun_count = self.watchdog.xrun_count.saturating_add(1);
        }
        if sample.buffer_underrun {
            self.watchdog.underrun_count = self.watchdog.underrun_count.saturating_add(1);
        }

        let elapsed_since_start = sample
            .wall_elapsed_ms
            .saturating_sub(self.watchdog.start_wall_ms);
        if elapsed_since_start > self.config.max_wall_timeout_ms {
            return self
                .trigger_watchdog_fault(sample.wall_elapsed_ms, FaultReason::TotalWallTimeout);
        }
        if sample.cycle_duration_ms > self.config.per_cycle_timeout_ms {
            return self
                .trigger_watchdog_fault(sample.wall_elapsed_ms, FaultReason::SingleCycleTimeout);
        }

        if sample.frames_rendered == 0 {
            self.watchdog.consecutive_stall_cycles =
                self.watchdog.consecutive_stall_cycles.saturating_add(1);
            if self.watchdog.consecutive_stall_cycles >= self.config.max_stall_cycles {
                return self.trigger_watchdog_fault(
                    sample.wall_elapsed_ms,
                    FaultReason::StallCyclesExceeded,
                );
            }
        } else {
            self.watchdog.consecutive_stall_cycles = 0;
            let added = u64::from(sample.frames_rendered);
            match self.phase {
                FreewheelPhase::Exporting => {
                    let next = self
                        .watchdog
                        .total_rendered_frames
                        .checked_add(added)
                        .ok_or_else(|| {
                            self.watchdog.last_fault = Some(FaultReason::FrameCounterOverflow);
                            FreewheelError::WatchdogFault(FaultReason::FrameCounterOverflow)
                        })?;
                    self.watchdog.total_rendered_frames = next;
                }
                FreewheelPhase::DrainingTail => {
                    let next = self
                        .watchdog
                        .total_tail_frames_rendered
                        .checked_add(added)
                        .ok_or_else(|| {
                            self.watchdog.last_fault = Some(FaultReason::FrameCounterOverflow);
                            FreewheelError::WatchdogFault(FaultReason::FrameCounterOverflow)
                        })?;
                    self.watchdog.total_tail_frames_rendered = next;
                }
                _ => {}
            }
        }

        let slow_warn = sample.cycle_duration_ms >= self.config.slow_cycle_warn_ms();
        if slow_warn {
            self.watchdog.slow_cycle_count = self.watchdog.slow_cycle_count.saturating_add(1);
            self.record_event(
                sample.wall_elapsed_ms,
                self.phase,
                self.phase,
                SwitchEventKind::SlowCycleWarning,
                "单周期耗时接近看门狗阈值",
            );
        } else {
            self.record_event(
                sample.wall_elapsed_ms,
                self.phase,
                self.phase,
                SwitchEventKind::CycleCompleted,
                "离线渲染周期完成",
            );
        }

        if self.phase == FreewheelPhase::Exporting
            && self.watchdog.total_rendered_frames >= self.config.total_export_frames
        {
            if self.config.drain_tail_frames > 0 {
                self.transition_to(
                    FreewheelPhase::DrainingTail,
                    sample.wall_elapsed_ms,
                    SwitchEventKind::TailDrainStarted,
                    "主体导出完成，进入尾音冲刷阶段",
                )?;
                return Ok(WatchdogAction::TriggerDrain);
            }
            return Ok(WatchdogAction::TriggerDrain);
        }

        if self.phase == FreewheelPhase::DrainingTail
            && self.watchdog.total_tail_frames_rendered >= self.config.drain_tail_frames
        {
            return Ok(WatchdogAction::TriggerDrain);
        }

        if slow_warn {
            Ok(WatchdogAction::WarnSlowCycle)
        } else {
            Ok(WatchdogAction::Continue)
        }
    }

    pub fn begin_exit(&mut self, wall_ms: u64) -> Result<(), FreewheelError> {
        self.ensure_not_terminal()?;
        self.ensure_monotonic(wall_ms)?;
        self.mode = CallbackMode::RestoringRealtime;
        self.watchdog.last_wall_ms = wall_ms;
        self.watchdog.exit_requested_wall_ms = Some(wall_ms);
        self.transition_to(
            FreewheelPhase::ExitingFreewheel,
            wall_ms,
            SwitchEventKind::RequestedExit,
            "开始退出自由滚转并恢复实时回调",
        )?;
        Ok(())
    }

    pub fn complete_restore(
        &mut self,
        wall_ms: u64,
        observed_mode: CallbackMode,
        restored_ports: &BTreeMap<String, u16>,
    ) -> Result<ExportSessionReport, FreewheelError> {
        self.ensure_not_terminal()?;
        self.ensure_monotonic(wall_ms)?;
        if self.phase != FreewheelPhase::ExitingFreewheel {
            return Err(FreewheelError::InvalidTransition {
                from: self.phase,
                to: FreewheelPhase::RestoredRealtime,
            });
        }
        if let Some(exit_start) = self.watchdog.exit_requested_wall_ms
            && wall_ms.saturating_sub(exit_start) > self.config.restore_timeout_ms
        {
            self.watchdog.last_fault = Some(FaultReason::RestoreTimeout);
            self.transition_to(
                FreewheelPhase::TimedOut,
                wall_ms,
                SwitchEventKind::SessionFaulted,
                "恢复实时回调超过超时阈值",
            )?;
            return Err(FreewheelError::WatchdogFault(FaultReason::RestoreTimeout));
        }
        if self.config.require_realtime_restore && observed_mode != CallbackMode::Realtime {
            self.watchdog.last_fault = Some(FaultReason::CallbackModeMismatch);
            self.transition_to(
                FreewheelPhase::Faulted,
                wall_ms,
                SwitchEventKind::SessionFaulted,
                "退出自由滚转后未恢复至实时回调模式",
            )?;
            return Err(FreewheelError::CallbackModeMismatch {
                expected: CallbackMode::Realtime,
                observed: observed_mode,
            });
        }
        let saved = self
            .saved_port_snapshot
            .as_ref()
            .ok_or(FreewheelError::MissingPortSnapshot)?;
        if let Err(err) = verify_port_snapshot_eq(saved, restored_ports) {
            self.watchdog.last_fault = Some(FaultReason::PortTopologyDrift);
            self.transition_to(
                FreewheelPhase::Faulted,
                wall_ms,
                SwitchEventKind::SessionFaulted,
                "恢复实时模式后端口拓扑校验失败",
            )?;
            return Err(err);
        }

        self.mode = observed_mode;
        self.watchdog.last_wall_ms = wall_ms;
        self.record_event(
            wall_ms,
            self.phase,
            self.phase,
            SwitchEventKind::CallbackRestoredToRealtime,
            "已确认回调恢复至实时模式",
        );
        self.record_event(
            wall_ms,
            self.phase,
            self.phase,
            SwitchEventKind::PortsVerified,
            "实时端口拓扑与导出前快照一致",
        );
        self.transition_to(
            FreewheelPhase::RestoredRealtime,
            wall_ms,
            SwitchEventKind::SessionCompleted,
            "自由滚转离线导出会话正常完成",
        )?;
        Ok(self.report())
    }

    pub fn abort(
        &mut self,
        wall_ms: u64,
        reason: FaultReason,
    ) -> Result<WatchdogAction, FreewheelError> {
        self.ensure_not_terminal()?;
        self.ensure_monotonic(wall_ms)?;
        self.watchdog.last_wall_ms = wall_ms;
        self.watchdog.last_fault = Some(reason);
        if self.config.allow_partial_flush_on_abort && self.watchdog.total_rendered_frames > 0 {
            self.partial_flush_performed = true;
            self.record_event(
                wall_ms,
                self.phase,
                self.phase,
                SwitchEventKind::PartialFlushCompleted,
                "中止时已执行部分渲染数据安全落盘",
            );
        }
        let target_phase = match reason {
            FaultReason::TotalWallTimeout
            | FaultReason::SingleCycleTimeout
            | FaultReason::StallCyclesExceeded
            | FaultReason::RestoreTimeout => FreewheelPhase::TimedOut,
            FaultReason::ExternalAbort => FreewheelPhase::Aborted,
            FaultReason::CallbackModeMismatch
            | FaultReason::FrameCounterOverflow
            | FaultReason::PortTopologyDrift
            | FaultReason::ClientShutdown
            | FaultReason::InvalidTransition => FreewheelPhase::Faulted,
        };
        let event_kind = if target_phase == FreewheelPhase::Aborted {
            SwitchEventKind::SessionAborted
        } else {
            SwitchEventKind::SessionFaulted
        };
        self.mode = CallbackMode::RestoringRealtime;
        self.transition_to(target_phase, wall_ms, event_kind, reason.label_zh())?;
        Ok(WatchdogAction::AbortAndRestore(reason))
    }

    pub fn report(&self) -> ExportSessionReport {
        let elapsed_ms = self
            .watchdog
            .last_wall_ms
            .saturating_sub(self.watchdog.start_wall_ms);
        ExportSessionReport {
            final_phase: self.phase,
            callback_mode: self.mode,
            total_rendered_frames: self.watchdog.total_rendered_frames,
            total_tail_frames_rendered: self.watchdog.total_tail_frames_rendered,
            target_export_frames: self.config.total_export_frames,
            wall_elapsed_ms: elapsed_ms,
            completed_cycles: self.watchdog.completed_cycles,
            slow_cycle_count: self.watchdog.slow_cycle_count,
            xrun_count: self.watchdog.xrun_count,
            underrun_count: self.watchdog.underrun_count,
            max_cycle_duration_ms: self.watchdog.max_cycle_duration_ms,
            speedup_ratio: compute_speedup_ratio(
                self.watchdog.total_rendered_frames,
                self.config.sample_rate_hz,
                elapsed_ms,
            ),
            port_count_saved: self.saved_port_snapshot.as_ref().map_or(0, BTreeMap::len),
            partial_flush_performed: self.partial_flush_performed,
            fault_reason: self.watchdog.last_fault,
            event_count: self.events.len(),
        }
    }

    fn trigger_watchdog_fault(
        &mut self,
        wall_ms: u64,
        reason: FaultReason,
    ) -> Result<WatchdogAction, FreewheelError> {
        self.watchdog.last_fault = Some(reason);
        self.record_event(
            wall_ms,
            self.phase,
            self.phase,
            SwitchEventKind::WatchdogTriggered,
            reason.label_zh(),
        );
        self.abort(wall_ms, reason)
    }

    fn transition_to(
        &mut self,
        next: FreewheelPhase,
        wall_ms: u64,
        kind: SwitchEventKind,
        detail: &str,
    ) -> Result<(), FreewheelError> {
        if !self.phase.can_transition_to(next) {
            return Err(FreewheelError::InvalidTransition {
                from: self.phase,
                to: next,
            });
        }
        let prev = self.phase;
        self.phase = next;
        self.record_event(wall_ms, prev, next, kind, detail);
        Ok(())
    }

    fn record_event(
        &mut self,
        wall_ms: u64,
        from_phase: FreewheelPhase,
        to_phase: FreewheelPhase,
        kind: SwitchEventKind,
        detail: &str,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.events.push(SwitchEvent {
            seq,
            wall_ms,
            from_phase,
            to_phase,
            kind,
            rendered_frames: self.watchdog.total_rendered_frames,
            detail: detail.to_string(),
        });
    }

    fn ensure_not_terminal(&self) -> Result<(), FreewheelError> {
        if self.phase.is_terminal() {
            return Err(FreewheelError::SessionAlreadyTerminal(self.phase));
        }
        Ok(())
    }

    fn ensure_monotonic(&self, wall_ms: u64) -> Result<(), FreewheelError> {
        if wall_ms < self.watchdog.last_wall_ms {
            return Err(FreewheelError::NonMonotonicClock {
                previous_ms: self.watchdog.last_wall_ms,
                current_ms: wall_ms,
            });
        }
        Ok(())
    }
}

pub fn estimate_export_duration_ms(frames: u64, sample_rate_hz: u32) -> u64 {
    if sample_rate_hz == 0 {
        return 0;
    }
    let numerator = u128::from(frames).saturating_mul(1_000);
    let denom = u128::from(sample_rate_hz);
    let ms = numerator.div_ceil(denom);
    u64::try_from(ms).unwrap_or(u64::MAX)
}

pub fn compute_speedup_ratio(
    rendered_frames: u64,
    sample_rate_hz: u32,
    wall_elapsed_ms: u64,
) -> f64 {
    if sample_rate_hz == 0 || wall_elapsed_ms == 0 || rendered_frames == 0 {
        return 0.0;
    }
    let audio_ms = (rendered_frames as f64 * 1_000.0) / f64::from(sample_rate_hz);
    audio_ms / (wall_elapsed_ms as f64)
}

pub fn verify_port_snapshot_eq(
    expected: &BTreeMap<String, u16>,
    actual: &BTreeMap<String, u16>,
) -> Result<(), FreewheelError> {
    if expected.len() != actual.len() {
        return Err(FreewheelError::PortSnapshotMismatch(format!(
            "端口数量不一致：期望 {}，实际 {}",
            expected.len(),
            actual.len()
        )));
    }
    for (name, exp_ch) in expected {
        match actual.get(name) {
            Some(act_ch) if act_ch == exp_ch => {}
            Some(act_ch) => {
                return Err(FreewheelError::PortSnapshotMismatch(format!(
                    "端口 {} 通道索引变化：期望 {}，实际 {}",
                    name, exp_ch, act_ch
                )));
            }
            None => {
                return Err(FreewheelError::PortSnapshotMismatch(format!(
                    "缺少已保存端口：{}",
                    name
                )));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
