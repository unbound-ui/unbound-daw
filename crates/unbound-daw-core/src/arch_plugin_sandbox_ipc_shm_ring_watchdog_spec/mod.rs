use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SLOT_COUNT: u32 = 4;
const MAX_SLOT_COUNT: u32 = 65_536;
const MIN_ALIGNMENT_BYTES: u32 = 64;
const MAX_ALIGNMENT_BYTES: u32 = 4_096;
const MAX_SLOT_PAYLOAD_BYTES: u32 = 1_048_576;
const MIN_HEADER_BYTES: u32 = 64;
const MAX_HISTORY_LEN: usize = 64;
const PPM_SCALE: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RingChannelKind {
    AudioInput,
    AudioOutput,
    MidiEvents,
    ParameterAutomation,
    ControlTelemetry,
}

impl RingChannelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioInput => "音频输入",
            Self::AudioOutput => "音频输出",
            Self::MidiEvents => "MIDI事件",
            Self::ParameterAutomation => "参数自动化",
            Self::ControlTelemetry => "控制遥测",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatchdogState {
    Healthy,
    LagWarning,
    Stalled,
    OverrunFault,
    UnderrunFault,
    HeartbeatTimeout,
    Quarantined,
    Recovering,
}

impl WatchdogState {
    pub fn is_fault(self) -> bool {
        matches!(
            self,
            Self::Stalled | Self::OverrunFault | Self::UnderrunFault | Self::HeartbeatTimeout
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::LagWarning => "延迟预警",
            Self::Stalled => "停滞故障",
            Self::OverrunFault => "溢出故障",
            Self::UnderrunFault => "欠载故障",
            Self::HeartbeatTimeout => "心跳超时",
            Self::Quarantined => "已隔离",
            Self::Recovering => "恢复中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SandboxRecoveryAction {
    None,
    EmitAlert,
    DrainStaleSlots,
    SoftResetCursors,
    BypassPlugin,
    RestartWorker,
    QuarantinePlugin,
}

impl SandboxRecoveryAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无操作",
            Self::EmitAlert => "发送告警",
            Self::DrainStaleSlots => "排空过期槽位",
            Self::SoftResetCursors => "软重置游标",
            Self::BypassPlugin => "旁路插件",
            Self::RestartWorker => "重启沙箱工作进程",
            Self::QuarantinePlugin => "隔离插件",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatchdogError {
    InvalidChannelId,
    InvalidSlotCount(u32),
    InvalidSlotPayload(u32),
    InvalidAlignment(u32),
    InvalidHeaderSize(u32),
    InvalidInFlightLimit(u32, u32),
    InvalidPolicyTimeout(&'static str, u64),
    InvalidPolicyThreshold(u32),
    InvalidMaxRecoveryAttempts(u32),
    InvalidSupervisorCapacity(usize),
    SupervisorCapacityReached(usize),
    DuplicateChannel(String),
    UnknownChannel(String),
    InvalidTimestampRegression(u64, u64),
    CursorRollback(String, u64, u64),
    SlotCapacityExceeded(u64, u64),
    ChannelAlreadyQuarantined(String),
    RecoveryNotAllowed(String, WatchdogState),
    RecoveryExhausted(String, u32),
    CooldownNotElapsed(String, u64, u64),
    OverflowCalculatedSize,
}

impl fmt::Display for WatchdogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId => write!(f, "通道标识不能为空且不能包含首尾空白字符"),
            Self::InvalidSlotCount(n) => {
                write!(
                    f,
                    "环形缓冲槽位数量无效：{n}，必须为 {MIN_SLOT_COUNT} 至 {MAX_SLOT_COUNT} 之间的二次幂"
                )
            }
            Self::InvalidSlotPayload(bytes) => {
                write!(
                    f,
                    "槽位载荷字节数无效：{bytes}，必须大于 0 且不超过 {MAX_SLOT_PAYLOAD_BYTES} 并按对齐字节整除"
                )
            }
            Self::InvalidAlignment(align) => {
                write!(
                    f,
                    "共享内存对齐字节数无效：{align}，必须为 {MIN_ALIGNMENT_BYTES} 至 {MAX_ALIGNMENT_BYTES} 之间的二次幂"
                )
            }
            Self::InvalidHeaderSize(header) => {
                write!(
                    f,
                    "共享内存头部字节数无效：{header}，必须不小于 {MIN_HEADER_BYTES} 且按对齐字节整除"
                )
            }
            Self::InvalidInFlightLimit(limit, total) => {
                write!(
                    f,
                    "在途槽位上限无效：{limit}，必须大于 0 且严格小于总槽位数 {total}"
                )
            }
            Self::InvalidPolicyTimeout(name, value) => {
                write!(
                    f,
                    "看门狗超时策略参数 {name} 无效：{value} 毫秒，必须大于 0"
                )
            }
            Self::InvalidPolicyThreshold(ppm) => {
                write!(
                    f,
                    "看门狗水位预警阈值无效：{ppm}，必须介于 1 至 {PPM_SCALE} 之间"
                )
            }
            Self::InvalidMaxRecoveryAttempts(attempts) => {
                write!(f, "最大恢复尝试次数无效：{attempts}，必须大于 0")
            }
            Self::InvalidSupervisorCapacity(cap) => {
                write!(f, "看门狗监督器最大通道容量无效：{cap}，必须大于 0")
            }
            Self::SupervisorCapacityReached(cap) => {
                write!(f, "看门狗监督器已达最大通道容量上限：{cap}")
            }
            Self::DuplicateChannel(id) => write!(f, "通道标识重复注册：{id}"),
            Self::UnknownChannel(id) => write!(f, "未找到指定的环形缓冲通道：{id}"),
            Self::InvalidTimestampRegression(prev, next) => {
                write!(f, "单调时间戳发生回退：上次 {prev} 毫秒，当前 {next} 毫秒")
            }
            Self::CursorRollback(id, prev, next) => {
                write!(f, "通道 {id} 游标发生非法回退：上次 {prev}，当前 {next}")
            }
            Self::SlotCapacityExceeded(used, cap) => {
                write!(f, "环形缓冲未读槽位超出容量：当前 {used}，容量 {cap}")
            }
            Self::ChannelAlreadyQuarantined(id) => write!(f, "通道 {id} 已处于隔离状态"),
            Self::RecoveryNotAllowed(id, state) => {
                write!(
                    f,
                    "通道 {id} 当前状态为 {}，不允许启动恢复流程",
                    state.label_zh()
                )
            }
            Self::RecoveryExhausted(id, max_attempts) => {
                write!(f, "通道 {id} 恢复尝试次数已耗尽，上限 {max_attempts} 次")
            }
            Self::CooldownNotElapsed(id, now, until) => {
                write!(
                    f,
                    "通道 {id} 隔离冷却期未结束：当前 {now} 毫秒，允许恢复时间 {until} 毫秒"
                )
            }
            Self::OverflowCalculatedSize => write!(f, "共享内存区域字节数计算发生算术溢出"),
        }
    }
}

impl std::error::Error for WatchdogError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRingLayoutSpec {
    pub channel_id: String,
    pub kind: RingChannelKind,
    pub slot_count: u32,
    pub slot_payload_bytes: u32,
    pub header_bytes: u32,
    pub max_in_flight_slots: u32,
    pub alignment_bytes: u32,
}

impl ShmRingLayoutSpec {
    pub fn new(
        channel_id: impl Into<String>,
        kind: RingChannelKind,
        slot_count: u32,
        slot_payload_bytes: u32,
        header_bytes: u32,
        max_in_flight_slots: u32,
        alignment_bytes: u32,
    ) -> Result<Self, WatchdogError> {
        let spec = Self {
            channel_id: channel_id.into(),
            kind,
            slot_count,
            slot_payload_bytes,
            header_bytes,
            max_in_flight_slots,
            alignment_bytes,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn is_power_of_two_slots(&self) -> bool {
        self.slot_count.is_power_of_two()
    }

    pub fn validate(&self) -> Result<(), WatchdogError> {
        if self.channel_id.is_empty() || self.channel_id.trim() != self.channel_id {
            return Err(WatchdogError::InvalidChannelId);
        }
        if !self.alignment_bytes.is_power_of_two()
            || self.alignment_bytes < MIN_ALIGNMENT_BYTES
            || self.alignment_bytes > MAX_ALIGNMENT_BYTES
        {
            return Err(WatchdogError::InvalidAlignment(self.alignment_bytes));
        }
        if !self.slot_count.is_power_of_two()
            || self.slot_count < MIN_SLOT_COUNT
            || self.slot_count > MAX_SLOT_COUNT
        {
            return Err(WatchdogError::InvalidSlotCount(self.slot_count));
        }
        if self.slot_payload_bytes == 0
            || self.slot_payload_bytes > MAX_SLOT_PAYLOAD_BYTES
            || !self.slot_payload_bytes.is_multiple_of(self.alignment_bytes)
        {
            return Err(WatchdogError::InvalidSlotPayload(self.slot_payload_bytes));
        }
        if self.header_bytes < MIN_HEADER_BYTES
            || !self.header_bytes.is_multiple_of(self.alignment_bytes)
        {
            return Err(WatchdogError::InvalidHeaderSize(self.header_bytes));
        }
        if self.max_in_flight_slots == 0 || self.max_in_flight_slots >= self.slot_count {
            return Err(WatchdogError::InvalidInFlightLimit(
                self.max_in_flight_slots,
                self.slot_count,
            ));
        }
        let _ = self.total_region_bytes()?;
        Ok(())
    }

    pub fn total_data_bytes(&self) -> Result<u64, WatchdogError> {
        let count = u64::from(self.slot_count);
        let payload = u64::from(self.slot_payload_bytes);
        count
            .checked_mul(payload)
            .ok_or(WatchdogError::OverflowCalculatedSize)
    }

    pub fn total_region_bytes(&self) -> Result<u64, WatchdogError> {
        let data = self.total_data_bytes()?;
        u64::from(self.header_bytes)
            .checked_add(data)
            .ok_or(WatchdogError::OverflowCalculatedSize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingCursorSnapshot {
    pub write_index: u64,
    pub read_index: u64,
    pub dropped_frames: u64,
    pub overrun_count: u64,
    pub underrun_count: u64,
    pub last_heartbeat_ms: u64,
    pub sequence_epoch: u64,
}

impl RingCursorSnapshot {
    pub fn available_to_read(&self) -> Result<u64, WatchdogError> {
        if self.write_index < self.read_index {
            return Err(WatchdogError::CursorRollback(
                String::from("快照"),
                self.read_index,
                self.write_index,
            ));
        }
        Ok(self.write_index - self.read_index)
    }

    pub fn available_to_write(&self, slot_count: u32) -> Result<u64, WatchdogError> {
        let used = self.available_to_read()?;
        let cap = u64::from(slot_count);
        if used > cap {
            return Err(WatchdogError::SlotCapacityExceeded(used, cap));
        }
        Ok(cap - used)
    }

    pub fn fill_ratio_ppm(&self, slot_count: u32) -> Result<u32, WatchdogError> {
        let used = self.available_to_read()?;
        let cap = u64::from(slot_count);
        if cap == 0 {
            return Err(WatchdogError::InvalidSlotCount(slot_count));
        }
        if used > cap {
            return Err(WatchdogError::SlotCapacityExceeded(used, cap));
        }
        let numerator = used
            .checked_mul(u64::from(PPM_SCALE))
            .ok_or(WatchdogError::OverflowCalculatedSize)?;
        let ratio = numerator / cap;
        u32::try_from(ratio).map_err(|_| WatchdogError::OverflowCalculatedSize)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchdogPolicy {
    pub stall_timeout_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub warning_fill_ppm: u32,
    pub max_consecutive_overruns: u32,
    pub max_consecutive_underruns: u32,
    pub max_recovery_attempts: u32,
    pub cooldown_ms: u64,
    pub auto_bypass_on_quarantine: bool,
}

impl WatchdogPolicy {
    pub fn default_realtime() -> Self {
        Self {
            stall_timeout_ms: 120,
            heartbeat_timeout_ms: 250,
            warning_fill_ppm: 750_000,
            max_consecutive_overruns: 3,
            max_consecutive_underruns: 4,
            max_recovery_attempts: 3,
            cooldown_ms: 5_000,
            auto_bypass_on_quarantine: true,
        }
    }

    pub fn validate(&self) -> Result<(), WatchdogError> {
        if self.stall_timeout_ms == 0 {
            return Err(WatchdogError::InvalidPolicyTimeout(
                "stall_timeout_ms",
                self.stall_timeout_ms,
            ));
        }
        if self.heartbeat_timeout_ms == 0 {
            return Err(WatchdogError::InvalidPolicyTimeout(
                "heartbeat_timeout_ms",
                self.heartbeat_timeout_ms,
            ));
        }
        if self.cooldown_ms == 0 {
            return Err(WatchdogError::InvalidPolicyTimeout(
                "cooldown_ms",
                self.cooldown_ms,
            ));
        }
        if self.warning_fill_ppm == 0 || self.warning_fill_ppm > PPM_SCALE {
            return Err(WatchdogError::InvalidPolicyThreshold(self.warning_fill_ppm));
        }
        if self.max_consecutive_overruns == 0 {
            return Err(WatchdogError::InvalidPolicyThreshold(
                self.max_consecutive_overruns,
            ));
        }
        if self.max_consecutive_underruns == 0 {
            return Err(WatchdogError::InvalidPolicyThreshold(
                self.max_consecutive_underruns,
            ));
        }
        if self.max_recovery_attempts == 0 {
            return Err(WatchdogError::InvalidMaxRecoveryAttempts(
                self.max_recovery_attempts,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogTransition {
    pub timestamp_ms: u64,
    pub from_state: WatchdogState,
    pub to_state: WatchdogState,
    pub action: SandboxRecoveryAction,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelWatchdogEntry {
    pub layout: ShmRingLayoutSpec,
    pub policy: WatchdogPolicy,
    pub last_cursor: RingCursorSnapshot,
    pub state: WatchdogState,
    pub consecutive_overruns: u32,
    pub consecutive_underruns: u32,
    pub last_progress_ms: u64,
    pub last_sample_ms: u64,
    pub last_heartbeat_ms: u64,
    pub recovery_attempts: u32,
    pub total_faults: u64,
    pub quarantine_until_ms: Option<u64>,
    pub transitions: Vec<WatchdogTransition>,
}

impl ChannelWatchdogEntry {
    fn record_transition(
        &mut self,
        timestamp_ms: u64,
        to_state: WatchdogState,
        action: SandboxRecoveryAction,
        reason_zh: impl Into<String>,
    ) {
        if self.state == to_state && action == SandboxRecoveryAction::None {
            return;
        }
        let transition = WatchdogTransition {
            timestamp_ms,
            from_state: self.state,
            to_state,
            action,
            reason_zh: reason_zh.into(),
        };
        if self.transitions.len() >= MAX_HISTORY_LEN {
            self.transitions.remove(0);
        }
        self.transitions.push(transition);
        self.state = to_state;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchdogSummaryReport {
    pub total_channels: usize,
    pub healthy_count: usize,
    pub warning_count: usize,
    pub fault_count: usize,
    pub quarantined_count: usize,
    pub recovering_count: usize,
    pub total_region_bytes: u64,
    pub total_dropped_frames: u64,
    pub total_overruns: u64,
    pub total_underruns: u64,
}

#[derive(Debug, Clone)]
pub struct RingWatchdogSupervisor {
    entries: BTreeMap<String, ChannelWatchdogEntry>,
    quarantined_ids: BTreeSet<String>,
    max_channels: usize,
}

impl RingWatchdogSupervisor {
    pub fn new(max_channels: usize) -> Result<Self, WatchdogError> {
        if max_channels == 0 {
            return Err(WatchdogError::InvalidSupervisorCapacity(max_channels));
        }
        Ok(Self {
            entries: BTreeMap::new(),
            quarantined_ids: BTreeSet::new(),
            max_channels,
        })
    }

    pub fn register_channel(
        &mut self,
        layout: ShmRingLayoutSpec,
        policy: WatchdogPolicy,
        now_ms: u64,
    ) -> Result<(), WatchdogError> {
        layout.validate()?;
        policy.validate()?;
        if self.entries.contains_key(&layout.channel_id) {
            return Err(WatchdogError::DuplicateChannel(layout.channel_id));
        }
        if self.entries.len() >= self.max_channels {
            return Err(WatchdogError::SupervisorCapacityReached(self.max_channels));
        }
        let id = layout.channel_id.clone();
        let entry = ChannelWatchdogEntry {
            layout,
            policy,
            last_cursor: RingCursorSnapshot {
                write_index: 0,
                read_index: 0,
                dropped_frames: 0,
                overrun_count: 0,
                underrun_count: 0,
                last_heartbeat_ms: now_ms,
                sequence_epoch: 0,
            },
            state: WatchdogState::Healthy,
            consecutive_overruns: 0,
            consecutive_underruns: 0,
            last_progress_ms: now_ms,
            last_sample_ms: now_ms,
            last_heartbeat_ms: now_ms,
            recovery_attempts: 0,
            total_faults: 0,
            quarantine_until_ms: None,
            transitions: Vec::new(),
        };
        self.entries.insert(id, entry);
        Ok(())
    }

    pub fn remove_channel(
        &mut self,
        channel_id: &str,
    ) -> Result<ChannelWatchdogEntry, WatchdogError> {
        self.quarantined_ids.remove(channel_id);
        self.entries
            .remove(channel_id)
            .ok_or_else(|| WatchdogError::UnknownChannel(channel_id.to_owned()))
    }

    pub fn report_heartbeat(&mut self, channel_id: &str, now_ms: u64) -> Result<(), WatchdogError> {
        let entry = self
            .entries
            .get_mut(channel_id)
            .ok_or_else(|| WatchdogError::UnknownChannel(channel_id.to_owned()))?;
        if now_ms < entry.last_heartbeat_ms {
            return Err(WatchdogError::InvalidTimestampRegression(
                entry.last_heartbeat_ms,
                now_ms,
            ));
        }
        entry.last_heartbeat_ms = now_ms;
        entry.last_cursor.last_heartbeat_ms = now_ms;
        Ok(())
    }

    pub fn sample_cursor(
        &mut self,
        channel_id: &str,
        snapshot: RingCursorSnapshot,
        now_ms: u64,
    ) -> Result<SandboxRecoveryAction, WatchdogError> {
        let entry = self
            .entries
            .get_mut(channel_id)
            .ok_or_else(|| WatchdogError::UnknownChannel(channel_id.to_owned()))?;
        if entry.state == WatchdogState::Quarantined {
            return Err(WatchdogError::ChannelAlreadyQuarantined(
                channel_id.to_owned(),
            ));
        }
        if now_ms < entry.last_sample_ms {
            return Err(WatchdogError::InvalidTimestampRegression(
                entry.last_sample_ms,
                now_ms,
            ));
        }
        let fill_ppm = snapshot.fill_ratio_ppm(entry.layout.slot_count)?;
        if snapshot.sequence_epoch < entry.last_cursor.sequence_epoch {
            return Err(WatchdogError::CursorRollback(
                channel_id.to_owned(),
                entry.last_cursor.sequence_epoch,
                snapshot.sequence_epoch,
            ));
        }
        let same_epoch = snapshot.sequence_epoch == entry.last_cursor.sequence_epoch;
        if same_epoch {
            if snapshot.write_index < entry.last_cursor.write_index {
                return Err(WatchdogError::CursorRollback(
                    channel_id.to_owned(),
                    entry.last_cursor.write_index,
                    snapshot.write_index,
                ));
            }
            if snapshot.read_index < entry.last_cursor.read_index {
                return Err(WatchdogError::CursorRollback(
                    channel_id.to_owned(),
                    entry.last_cursor.read_index,
                    snapshot.read_index,
                ));
            }
        }

        let progressed = !same_epoch
            || snapshot.write_index > entry.last_cursor.write_index
            || snapshot.read_index > entry.last_cursor.read_index;
        let overrun_delta = snapshot
            .overrun_count
            .saturating_sub(entry.last_cursor.overrun_count);
        let underrun_delta = snapshot
            .underrun_count
            .saturating_sub(entry.last_cursor.underrun_count);

        if snapshot.last_heartbeat_ms > entry.last_heartbeat_ms {
            entry.last_heartbeat_ms = snapshot.last_heartbeat_ms;
        }
        entry.last_cursor = snapshot;
        entry.last_sample_ms = now_ms;
        if progressed {
            entry.last_progress_ms = now_ms;
        }

        if overrun_delta > 0 {
            entry.consecutive_overruns = entry.consecutive_overruns.saturating_add(1);
        } else {
            entry.consecutive_overruns = 0;
        }
        if underrun_delta > 0 {
            entry.consecutive_underruns = entry.consecutive_underruns.saturating_add(1);
        } else {
            entry.consecutive_underruns = 0;
        }

        let heartbeat_elapsed = now_ms.saturating_sub(entry.last_heartbeat_ms);
        let stall_elapsed = now_ms.saturating_sub(entry.last_progress_ms);
        let used_slots = snapshot.available_to_read()?;

        if heartbeat_elapsed >= entry.policy.heartbeat_timeout_ms {
            entry.total_faults = entry.total_faults.saturating_add(1);
            let action = if entry.recovery_attempts >= entry.policy.max_recovery_attempts {
                entry.quarantine_until_ms = Some(now_ms.saturating_add(entry.policy.cooldown_ms));
                self.quarantined_ids.insert(channel_id.to_owned());
                entry.record_transition(
                    now_ms,
                    WatchdogState::Quarantined,
                    SandboxRecoveryAction::QuarantinePlugin,
                    "心跳超时且恢复次数耗尽，执行插件隔离",
                );
                if entry.policy.auto_bypass_on_quarantine {
                    SandboxRecoveryAction::BypassPlugin
                } else {
                    SandboxRecoveryAction::QuarantinePlugin
                }
            } else {
                entry.record_transition(
                    now_ms,
                    WatchdogState::HeartbeatTimeout,
                    SandboxRecoveryAction::RestartWorker,
                    "检测到沙箱心跳超时，触发工作进程重启",
                );
                SandboxRecoveryAction::RestartWorker
            };
            return Ok(action);
        }

        if entry.consecutive_overruns >= entry.policy.max_consecutive_overruns {
            entry.total_faults = entry.total_faults.saturating_add(1);
            let action = SandboxRecoveryAction::DrainStaleSlots;
            entry.record_transition(
                now_ms,
                WatchdogState::OverrunFault,
                action,
                "连续溢出超过阈值，排空过期槽位",
            );
            return Ok(action);
        }

        if entry.consecutive_underruns >= entry.policy.max_consecutive_underruns {
            entry.total_faults = entry.total_faults.saturating_add(1);
            let action = SandboxRecoveryAction::SoftResetCursors;
            entry.record_transition(
                now_ms,
                WatchdogState::UnderrunFault,
                action,
                "连续欠载超过阈值，执行游标软重置",
            );
            return Ok(action);
        }

        if stall_elapsed >= entry.policy.stall_timeout_ms && used_slots > 0 {
            entry.total_faults = entry.total_faults.saturating_add(1);
            let action = SandboxRecoveryAction::SoftResetCursors;
            entry.record_transition(
                now_ms,
                WatchdogState::Stalled,
                action,
                "环形缓冲读写游标停滞超时",
            );
            return Ok(action);
        }

        if fill_ppm >= entry.policy.warning_fill_ppm
            || used_slots > u64::from(entry.layout.max_in_flight_slots)
        {
            let action = SandboxRecoveryAction::EmitAlert;
            entry.record_transition(
                now_ms,
                WatchdogState::LagWarning,
                action,
                "环形缓冲水位达到预警阈值",
            );
            return Ok(action);
        }

        if entry.state != WatchdogState::Healthy {
            entry.record_transition(
                now_ms,
                WatchdogState::Healthy,
                SandboxRecoveryAction::None,
                "环形缓冲恢复健康运行状态",
            );
        }
        Ok(SandboxRecoveryAction::None)
    }

    pub fn tick(
        &mut self,
        now_ms: u64,
    ) -> Result<Vec<(String, WatchdogState, SandboxRecoveryAction)>, WatchdogError> {
        let mut events = Vec::new();
        for (id, entry) in &mut self.entries {
            if now_ms < entry.last_sample_ms {
                return Err(WatchdogError::InvalidTimestampRegression(
                    entry.last_sample_ms,
                    now_ms,
                ));
            }
            if entry.state == WatchdogState::Quarantined {
                continue;
            }
            let heartbeat_elapsed = now_ms.saturating_sub(entry.last_heartbeat_ms);
            if heartbeat_elapsed >= entry.policy.heartbeat_timeout_ms {
                entry.total_faults = entry.total_faults.saturating_add(1);
                if entry.recovery_attempts >= entry.policy.max_recovery_attempts {
                    entry.quarantine_until_ms =
                        Some(now_ms.saturating_add(entry.policy.cooldown_ms));
                    self.quarantined_ids.insert(id.clone());
                    let action = if entry.policy.auto_bypass_on_quarantine {
                        SandboxRecoveryAction::BypassPlugin
                    } else {
                        SandboxRecoveryAction::QuarantinePlugin
                    };
                    entry.record_transition(
                        now_ms,
                        WatchdogState::Quarantined,
                        action,
                        "巡检检测到心跳超时且恢复次数耗尽，进入隔离",
                    );
                    events.push((id.clone(), WatchdogState::Quarantined, action));
                } else {
                    let action = SandboxRecoveryAction::RestartWorker;
                    entry.record_transition(
                        now_ms,
                        WatchdogState::HeartbeatTimeout,
                        action,
                        "巡检检测到沙箱心跳超时",
                    );
                    events.push((id.clone(), WatchdogState::HeartbeatTimeout, action));
                }
            } else {
                let stall_elapsed = now_ms.saturating_sub(entry.last_progress_ms);
                let pending = entry
                    .last_cursor
                    .write_index
                    .saturating_sub(entry.last_cursor.read_index);
                if stall_elapsed >= entry.policy.stall_timeout_ms
                    && pending > 0
                    && entry.state != WatchdogState::Stalled
                {
                    entry.total_faults = entry.total_faults.saturating_add(1);
                    let action = SandboxRecoveryAction::SoftResetCursors;
                    entry.record_transition(
                        now_ms,
                        WatchdogState::Stalled,
                        action,
                        "巡检检测到环形缓冲游标停滞",
                    );
                    events.push((id.clone(), WatchdogState::Stalled, action));
                }
            }
            entry.last_sample_ms = now_ms;
        }
        Ok(events)
    }

    pub fn begin_recovery(
        &mut self,
        channel_id: &str,
        now_ms: u64,
    ) -> Result<SandboxRecoveryAction, WatchdogError> {
        let entry = self
            .entries
            .get_mut(channel_id)
            .ok_or_else(|| WatchdogError::UnknownChannel(channel_id.to_owned()))?;
        if now_ms < entry.last_sample_ms {
            return Err(WatchdogError::InvalidTimestampRegression(
                entry.last_sample_ms,
                now_ms,
            ));
        }
        let recoverable = entry.state.is_fault() || entry.state == WatchdogState::Quarantined;
        if !recoverable {
            return Err(WatchdogError::RecoveryNotAllowed(
                channel_id.to_owned(),
                entry.state,
            ));
        }
        if let Some(until_ms) = entry.quarantine_until_ms
            && now_ms < until_ms
        {
            return Err(WatchdogError::CooldownNotElapsed(
                channel_id.to_owned(),
                now_ms,
                until_ms,
            ));
        }
        if entry.recovery_attempts >= entry.policy.max_recovery_attempts {
            return Err(WatchdogError::RecoveryExhausted(
                channel_id.to_owned(),
                entry.policy.max_recovery_attempts,
            ));
        }
        entry.recovery_attempts = entry.recovery_attempts.saturating_add(1);
        entry.last_sample_ms = now_ms;
        entry.last_heartbeat_ms = now_ms;
        entry.last_progress_ms = now_ms;
        entry.consecutive_overruns = 0;
        entry.consecutive_underruns = 0;
        entry.quarantine_until_ms = None;
        self.quarantined_ids.remove(channel_id);
        let action = SandboxRecoveryAction::RestartWorker;
        entry.record_transition(
            now_ms,
            WatchdogState::Recovering,
            action,
            "已启动沙箱通道恢复流程",
        );
        Ok(action)
    }

    pub fn complete_recovery(
        &mut self,
        channel_id: &str,
        now_ms: u64,
    ) -> Result<(), WatchdogError> {
        let entry = self
            .entries
            .get_mut(channel_id)
            .ok_or_else(|| WatchdogError::UnknownChannel(channel_id.to_owned()))?;
        if entry.state != WatchdogState::Recovering {
            return Err(WatchdogError::RecoveryNotAllowed(
                channel_id.to_owned(),
                entry.state,
            ));
        }
        if now_ms < entry.last_sample_ms {
            return Err(WatchdogError::InvalidTimestampRegression(
                entry.last_sample_ms,
                now_ms,
            ));
        }
        entry.last_sample_ms = now_ms;
        entry.last_heartbeat_ms = now_ms;
        entry.last_progress_ms = now_ms;
        entry.last_cursor.sequence_epoch = entry.last_cursor.sequence_epoch.saturating_add(1);
        entry.last_cursor.write_index = 0;
        entry.last_cursor.read_index = 0;
        entry.last_cursor.last_heartbeat_ms = now_ms;
        entry.recovery_attempts = 0;
        entry.record_transition(
            now_ms,
            WatchdogState::Healthy,
            SandboxRecoveryAction::None,
            "沙箱通道恢复完成，已切换至新纪元",
        );
        Ok(())
    }

    pub fn channel_state(&self, channel_id: &str) -> Option<WatchdogState> {
        self.entries.get(channel_id).map(|e| e.state)
    }

    pub fn channel_entry(&self, channel_id: &str) -> Option<&ChannelWatchdogEntry> {
        self.entries.get(channel_id)
    }

    pub fn quarantined_channels(&self) -> &BTreeSet<String> {
        &self.quarantined_ids
    }

    pub fn summary_report(&self) -> Result<WatchdogSummaryReport, WatchdogError> {
        let mut healthy_count = 0usize;
        let mut warning_count = 0usize;
        let mut fault_count = 0usize;
        let mut quarantined_count = 0usize;
        let mut recovering_count = 0usize;
        let mut total_region_bytes = 0u64;
        let mut total_dropped_frames = 0u64;
        let mut total_overruns = 0u64;
        let mut total_underruns = 0u64;

        for entry in self.entries.values() {
            match entry.state {
                WatchdogState::Healthy => healthy_count += 1,
                WatchdogState::LagWarning => warning_count += 1,
                WatchdogState::Stalled
                | WatchdogState::OverrunFault
                | WatchdogState::UnderrunFault
                | WatchdogState::HeartbeatTimeout => fault_count += 1,
                WatchdogState::Quarantined => quarantined_count += 1,
                WatchdogState::Recovering => recovering_count += 1,
            }
            let region = entry.layout.total_region_bytes()?;
            total_region_bytes = total_region_bytes
                .checked_add(region)
                .ok_or(WatchdogError::OverflowCalculatedSize)?;
            total_dropped_frames =
                total_dropped_frames.saturating_add(entry.last_cursor.dropped_frames);
            total_overruns = total_overruns.saturating_add(entry.last_cursor.overrun_count);
            total_underruns = total_underruns.saturating_add(entry.last_cursor.underrun_count);
        }

        Ok(WatchdogSummaryReport {
            total_channels: self.entries.len(),
            healthy_count,
            warning_count,
            fault_count,
            quarantined_count,
            recovering_count,
            total_region_bytes,
            total_dropped_frames,
            total_overruns,
            total_underruns,
        })
    }
}

#[cfg(test)]
mod tests;
