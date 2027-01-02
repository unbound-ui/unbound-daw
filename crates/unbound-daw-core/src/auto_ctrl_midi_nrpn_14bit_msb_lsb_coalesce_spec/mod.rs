use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NrpnError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    InvalidDataByte(u8),
    InvalidParameterValue(u16),
    InvalidParameterAddress(u16),
    NonMonotonicTimestamp { previous_us: u64, current_us: u64 },
    InvalidTimeoutConfig(&'static str),
    EmptyBatch,
}

impl NrpnError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidChannel(_) => "无效的 MIDI 通道编号，必须位于 0 至 15 范围内",
            Self::InvalidCcNumber(_) => "无效的控制器编号，必须位于 0 至 127 范围内",
            Self::InvalidDataByte(_) => "无效的 MIDI 数据字节，必须位于 0 至 127 范围内",
            Self::InvalidParameterValue(_) => "无效的 14 位参数值，必须位于 0 至 16383 范围内",
            Self::InvalidParameterAddress(_) => "无效的 14 位参数地址，必须位于 0 至 16383 范围内",
            Self::NonMonotonicTimestamp { .. } => "输入事件时间戳未保持单调递增，已拒绝乱序数据",
            Self::InvalidTimeoutConfig(detail) => detail,
            Self::EmptyBatch => "批处理 MIDI 控制事件列表不能为空",
        }
    }
}

impl fmt::Display for NrpnError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(channel) => {
                write!(formatter, "{}（当前值：{}）", self.as_str(), channel)
            }
            Self::InvalidCcNumber(cc) => {
                write!(formatter, "{}（当前值：{}）", self.as_str(), cc)
            }
            Self::InvalidDataByte(value) => {
                write!(formatter, "{}（当前值：{}）", self.as_str(), value)
            }
            Self::InvalidParameterValue(value) => {
                write!(formatter, "{}（当前值：{}）", self.as_str(), value)
            }
            Self::InvalidParameterAddress(address) => {
                write!(formatter, "{}（当前值：{}）", self.as_str(), address)
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => write!(
                formatter,
                "{}（上一时刻：{} 微秒，当前时刻：{} 微秒）",
                self.as_str(),
                previous_us,
                current_us
            ),
            Self::InvalidTimeoutConfig(detail) => write!(formatter, "超时策略配置无效：{}", detail),
            Self::EmptyBatch => write!(formatter, "{}", self.as_str()),
        }
    }
}

impl Error for NrpnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParameterKind {
    Nrpn,
    Rpn,
}

impl ParameterKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nrpn => "NRPN",
            Self::Rpn => "RPN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParameterAddress {
    kind: ParameterKind,
    msb: u8,
    lsb: u8,
}

impl ParameterAddress {
    pub fn new(kind: ParameterKind, msb: u8, lsb: u8) -> Result<Self, NrpnError> {
        if msb > 127 {
            return Err(NrpnError::InvalidDataByte(msb));
        }
        if lsb > 127 {
            return Err(NrpnError::InvalidDataByte(lsb));
        }
        Ok(Self { kind, msb, lsb })
    }

    pub fn from_u14(kind: ParameterKind, raw: u16) -> Result<Self, NrpnError> {
        if raw > 16383 {
            return Err(NrpnError::InvalidParameterAddress(raw));
        }
        let msb = ((raw >> 7) & 0x7f) as u8;
        let lsb = (raw & 0x7f) as u8;
        Ok(Self { kind, msb, lsb })
    }

    pub fn null_function(kind: ParameterKind) -> Self {
        Self {
            kind,
            msb: 127,
            lsb: 127,
        }
    }

    pub fn kind(self) -> ParameterKind {
        self.kind
    }

    pub fn msb(self) -> u8 {
        self.msb
    }

    pub fn lsb(self) -> u8 {
        self.lsb
    }

    pub fn to_u14(self) -> u16 {
        ((self.msb as u16) << 7) | (self.lsb as u16)
    }

    pub fn is_null_function(self) -> bool {
        self.msb == 127 && self.lsb == 127
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcEvent {
    channel: u8,
    cc: u8,
    value: u8,
    timestamp_us: u64,
}

impl MidiCcEvent {
    pub fn new(channel: u8, cc: u8, value: u8, timestamp_us: u64) -> Result<Self, NrpnError> {
        if channel > 15 {
            return Err(NrpnError::InvalidChannel(channel));
        }
        if cc > 127 {
            return Err(NrpnError::InvalidCcNumber(cc));
        }
        if value > 127 {
            return Err(NrpnError::InvalidDataByte(value));
        }
        Ok(Self {
            channel,
            cc,
            value,
            timestamp_us,
        })
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn cc(self) -> u8 {
        self.cc
    }

    pub fn value(self) -> u8 {
        self.value
    }

    pub fn timestamp_us(self) -> u64 {
        self.timestamp_us
    }

    pub fn is_managed_cc(self) -> bool {
        matches!(self.cc, 6 | 38 | 96 | 97 | 98 | 99 | 100 | 101)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceCommitMode {
    StrictBothBytes,
    MsbOnlyTimeoutCommit,
    MsbOnlyImmediateCommit,
    CoalesceWithFallbackCommit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncDecStepMode {
    OneStep,
    MultiplyByValue,
    MsbCoarse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeoutPolicy {
    pub selection_timeout_us: u64,
    pub data_entry_timeout_us: u64,
    pub commit_mode: DeviceCommitMode,
    pub inc_dec_mode: IncDecStepMode,
    pub auto_reset_after_null: bool,
    pub clamp_inc_dec: bool,
    pub preserve_last_lsb_on_msb_only: bool,
    pub max_audit_entries: usize,
}

impl TimeoutPolicy {
    pub fn default_strict() -> Self {
        Self {
            selection_timeout_us: 250_000,
            data_entry_timeout_us: 50_000,
            commit_mode: DeviceCommitMode::StrictBothBytes,
            inc_dec_mode: IncDecStepMode::OneStep,
            auto_reset_after_null: true,
            clamp_inc_dec: true,
            preserve_last_lsb_on_msb_only: false,
            max_audit_entries: 128,
        }
    }

    pub fn default_msb_only_timeout() -> Self {
        Self {
            selection_timeout_us: 300_000,
            data_entry_timeout_us: 25_000,
            commit_mode: DeviceCommitMode::MsbOnlyTimeoutCommit,
            inc_dec_mode: IncDecStepMode::MsbCoarse,
            auto_reset_after_null: true,
            clamp_inc_dec: true,
            preserve_last_lsb_on_msb_only: false,
            max_audit_entries: 128,
        }
    }

    pub fn default_rpn_standard() -> Self {
        Self {
            selection_timeout_us: 500_000,
            data_entry_timeout_us: 40_000,
            commit_mode: DeviceCommitMode::CoalesceWithFallbackCommit,
            inc_dec_mode: IncDecStepMode::MultiplyByValue,
            auto_reset_after_null: true,
            clamp_inc_dec: true,
            preserve_last_lsb_on_msb_only: false,
            max_audit_entries: 128,
        }
    }

    pub fn validate(&self) -> Result<(), NrpnError> {
        if self.selection_timeout_us == 0 {
            return Err(NrpnError::InvalidTimeoutConfig(
                "选址超时时间必须大于 0 微秒",
            ));
        }
        if self.data_entry_timeout_us == 0 {
            return Err(NrpnError::InvalidTimeoutConfig(
                "数据字节超时时间必须大于 0 微秒",
            ));
        }
        if self.data_entry_timeout_us > self.selection_timeout_us {
            return Err(NrpnError::InvalidTimeoutConfig(
                "数据字节超时时间不得大于选址超时时间",
            ));
        }
        if self.max_audit_entries == 0 {
            return Err(NrpnError::InvalidTimeoutConfig(
                "审计日志容量上限必须大于 0",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelPhase {
    Idle,
    SelectingAddress,
    ActiveReady,
    AwaitingDataLsb,
    AwaitingDataMsb,
    NullLocked,
}

impl ChannelPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::SelectingAddress => "选址中",
            Self::ActiveReady => "就绪",
            Self::AwaitingDataLsb => "等待低字节",
            Self::AwaitingDataMsb => "等待高字节",
            Self::NullLocked => "空功能已锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitReason {
    CompleteMsbLsb,
    CompleteLsbMsb,
    MsbOnlyImmediate,
    MsbOnlyTimeout,
    DataIncrement,
    DataDecrement,
    AddressSwitchFlush,
}

impl CommitReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::CompleteMsbLsb => "高低字节完整重组",
            Self::CompleteLsbMsb => "低高字节完整重组",
            Self::MsbOnlyImmediate => "仅高字节即时提交",
            Self::MsbOnlyTimeout => "仅高字节超时提交",
            Self::DataIncrement => "步进递增",
            Self::DataDecrement => "步进递减",
            Self::AddressSwitchFlush => "切换地址前提交",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscardReason {
    NullFunctionReset,
    SelectionTimeout,
    IncompleteDataTimeout,
    OrphanDataEntry,
    OrphanLsbTimeout,
    OrphanIncDec,
    AddressSwitchedBeforeComplete,
    ChannelManualReset,
    ParameterTypeSwitched,
}

impl DiscardReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::NullFunctionReset => "空功能重置丢弃",
            Self::SelectionTimeout => "选址超时丢弃",
            Self::IncompleteDataTimeout => "数据字节超时丢弃",
            Self::OrphanDataEntry => "无有效选址的孤立数据丢弃",
            Self::OrphanLsbTimeout => "孤立低字节超时丢弃",
            Self::OrphanIncDec => "无有效选址的步进指令丢弃",
            Self::AddressSwitchedBeforeComplete => "未完成即切换地址丢弃",
            Self::ChannelManualReset => "通道手动重置丢弃",
            Self::ParameterTypeSwitched => "参数类型切换丢弃",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmittedParameter {
    pub channel: u8,
    pub address: ParameterAddress,
    pub value: u16,
    pub msb: u8,
    pub lsb: u8,
    pub normalized: f64,
    pub timestamp_us: u64,
    pub reason: CommitReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscardedEvent {
    pub channel: u8,
    pub address: Option<ParameterAddress>,
    pub partial_msb: Option<u8>,
    pub partial_lsb: Option<u8>,
    pub timestamp_us: u64,
    pub reason: DiscardReason,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProcessOutcome {
    pub emitted: Vec<EmittedParameter>,
    pub discarded: Vec<DiscardedEvent>,
    pub passthrough: Option<MidiCcEvent>,
    pub null_reset_triggered: bool,
    pub channel_phase: Option<ChannelPhase>,
}

impl ProcessOutcome {
    fn merge(&mut self, other: Self) {
        self.emitted.extend(other.emitted);
        self.discarded.extend(other.discarded);
        if other.passthrough.is_some() {
            self.passthrough = other.passthrough;
        }
        self.null_reset_triggered |= other.null_reset_triggered;
        if other.channel_phase.is_some() {
            self.channel_phase = other.channel_phase;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelStats {
    pub emitted_count: u64,
    pub timeout_commit_count: u64,
    pub discarded_count: u64,
    pub null_reset_count: u64,
    pub inc_dec_count: u64,
    pub passthrough_count: u64,
    pub last_committed_values: BTreeMap<ParameterAddress, u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ChannelState {
    channel: u8,
    nrpn_msb: Option<u8>,
    nrpn_lsb: Option<u8>,
    rpn_msb: Option<u8>,
    rpn_lsb: Option<u8>,
    selecting_kind: Option<ParameterKind>,
    active_address: Option<ParameterAddress>,
    pending_data_msb: Option<u8>,
    pending_data_lsb: Option<u8>,
    pending_data_since_us: Option<u64>,
    selection_since_us: Option<u64>,
    last_activity_us: u64,
    phase: ChannelPhase,
    stats: ChannelStats,
}

impl ChannelState {
    fn new(channel: u8) -> Self {
        Self {
            channel,
            nrpn_msb: None,
            nrpn_lsb: None,
            rpn_msb: None,
            rpn_lsb: None,
            selecting_kind: None,
            active_address: None,
            pending_data_msb: None,
            pending_data_lsb: None,
            pending_data_since_us: None,
            selection_since_us: None,
            last_activity_us: 0,
            phase: ChannelPhase::Idle,
            stats: ChannelStats::default(),
        }
    }

    fn clear_address_bytes(&mut self) {
        self.nrpn_msb = None;
        self.nrpn_lsb = None;
        self.rpn_msb = None;
        self.rpn_lsb = None;
        self.selecting_kind = None;
        self.selection_since_us = None;
    }

    fn clear_pending_data(&mut self) {
        self.pending_data_msb = None;
        self.pending_data_lsb = None;
        self.pending_data_since_us = None;
    }

    fn has_pending_state(&self) -> bool {
        self.active_address.is_some()
            || self.selecting_kind.is_some()
            || self.pending_data_msb.is_some()
            || self.pending_data_lsb.is_some()
    }
}

pub struct CoalesceProcessor {
    channels: BTreeMap<u8, ChannelState>,
    default_policy: TimeoutPolicy,
    channel_overrides: BTreeMap<u8, TimeoutPolicy>,
    address_overrides: BTreeMap<(u8, ParameterAddress), DeviceCommitMode>,
    last_timestamp_us: u64,
    has_seen_timestamp: bool,
    audit_log: Vec<String>,
}

impl CoalesceProcessor {
    pub fn new(default_policy: TimeoutPolicy) -> Result<Self, NrpnError> {
        default_policy.validate()?;
        let mut channels = BTreeMap::new();
        for ch in 0u8..=15u8 {
            channels.insert(ch, ChannelState::new(ch));
        }
        Ok(Self {
            channels,
            default_policy,
            channel_overrides: BTreeMap::new(),
            address_overrides: BTreeMap::new(),
            last_timestamp_us: 0,
            has_seen_timestamp: false,
            audit_log: Vec::new(),
        })
    }

    pub fn set_channel_policy(
        &mut self,
        channel: u8,
        policy: TimeoutPolicy,
    ) -> Result<(), NrpnError> {
        validate_channel(channel)?;
        policy.validate()?;
        self.channel_overrides.insert(channel, policy);
        self.push_audit(format!(
            "通道 {} 已更新独立超时策略（选址 {} 微秒，数据 {} 微秒）",
            channel, policy.selection_timeout_us, policy.data_entry_timeout_us
        ));
        Ok(())
    }

    pub fn clear_channel_policy(&mut self, channel: u8) -> Result<(), NrpnError> {
        validate_channel(channel)?;
        self.channel_overrides.remove(&channel);
        self.push_audit(format!("通道 {} 已恢复默认超时策略", channel));
        Ok(())
    }

    pub fn set_address_commit_mode(
        &mut self,
        channel: u8,
        address: ParameterAddress,
        mode: DeviceCommitMode,
    ) -> Result<(), NrpnError> {
        validate_channel(channel)?;
        self.address_overrides.insert((channel, address), mode);
        Ok(())
    }

    pub fn clear_address_commit_mode(
        &mut self,
        channel: u8,
        address: ParameterAddress,
    ) -> Result<(), NrpnError> {
        validate_channel(channel)?;
        self.address_overrides.remove(&(channel, address));
        Ok(())
    }

    pub fn channel_phase(&self, channel: u8) -> Result<ChannelPhase, NrpnError> {
        let state = self.get_channel(channel)?;
        Ok(state.phase)
    }

    pub fn active_address(&self, channel: u8) -> Result<Option<ParameterAddress>, NrpnError> {
        let state = self.get_channel(channel)?;
        Ok(state.active_address)
    }

    pub fn last_value(
        &self,
        channel: u8,
        address: ParameterAddress,
    ) -> Result<Option<u16>, NrpnError> {
        let state = self.get_channel(channel)?;
        Ok(state.stats.last_committed_values.get(&address).copied())
    }

    pub fn channel_stats(&self, channel: u8) -> Result<&ChannelStats, NrpnError> {
        let state = self.get_channel(channel)?;
        Ok(&state.stats)
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn known_active_channels(&self) -> BTreeSet<u8> {
        let mut active = BTreeSet::new();
        for (ch, state) in &self.channels {
            if state.has_pending_state() {
                active.insert(*ch);
            }
        }
        active
    }

    pub fn process_batch(&mut self, events: &[MidiCcEvent]) -> Result<ProcessOutcome, NrpnError> {
        if events.is_empty() {
            return Err(NrpnError::EmptyBatch);
        }
        let mut combined = ProcessOutcome::default();
        for event in events {
            let step = self.process_event(*event)?;
            combined.merge(step);
        }
        Ok(combined)
    }

    pub fn process_event(&mut self, event: MidiCcEvent) -> Result<ProcessOutcome, NrpnError> {
        self.check_timestamp(event.timestamp_us)?;
        let mut outcome = self.flush_channel_timeouts(event.channel, event.timestamp_us);
        let policy = self.effective_policy(event.channel);
        let channel = event.channel;
        let cc = event.cc;
        let value = event.value;
        let ts = event.timestamp_us;

        if !event.is_managed_cc() {
            if let Some(state) = self.channels.get_mut(&channel) {
                state.stats.passthrough_count = state.stats.passthrough_count.saturating_add(1);
                outcome.channel_phase = Some(state.phase);
            }
            outcome.passthrough = Some(event);
            return Ok(outcome);
        }

        match cc {
            99 => self.handle_address_byte(
                channel,
                ParameterKind::Nrpn,
                true,
                value,
                ts,
                policy,
                &mut outcome,
            ),
            98 => self.handle_address_byte(
                channel,
                ParameterKind::Nrpn,
                false,
                value,
                ts,
                policy,
                &mut outcome,
            ),
            101 => self.handle_address_byte(
                channel,
                ParameterKind::Rpn,
                true,
                value,
                ts,
                policy,
                &mut outcome,
            ),
            100 => self.handle_address_byte(
                channel,
                ParameterKind::Rpn,
                false,
                value,
                ts,
                policy,
                &mut outcome,
            ),
            6 => self.handle_data_entry_msb(channel, value, ts, policy, &mut outcome),
            38 => self.handle_data_entry_lsb(channel, value, ts, policy, &mut outcome),
            96 => self.handle_inc_dec(channel, true, value, ts, policy, &mut outcome),
            97 => self.handle_inc_dec(channel, false, value, ts, policy, &mut outcome),
            _ => {}
        }

        if let Some(state) = self.channels.get(&channel) {
            outcome.channel_phase = Some(state.phase);
        }

        Ok(outcome)
    }

    pub fn flush_timeouts(&mut self, now_us: u64) -> Result<ProcessOutcome, NrpnError> {
        self.check_timestamp(now_us)?;
        let mut outcome = ProcessOutcome::default();
        for ch in 0u8..=15u8 {
            let sub = self.flush_channel_timeouts(ch, now_us);
            outcome.merge(sub);
        }
        Ok(outcome)
    }

    pub fn reset_channel(
        &mut self,
        channel: u8,
        timestamp_us: u64,
    ) -> Result<ProcessOutcome, NrpnError> {
        validate_channel(channel)?;
        self.check_timestamp(timestamp_us)?;
        let mut outcome = ProcessOutcome::default();
        if let Some(state) = self.channels.get_mut(&channel) {
            if state.has_pending_state() {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: state.active_address,
                    partial_msb: state.pending_data_msb,
                    partial_lsb: state.pending_data_lsb,
                    timestamp_us,
                    reason: DiscardReason::ChannelManualReset,
                    detail: format!("通道 {} 手动重置，已清理挂起选址与半包数据", channel),
                });
            }
            state.clear_address_bytes();
            state.clear_pending_data();
            state.active_address = None;
            state.last_activity_us = timestamp_us;
            state.phase = ChannelPhase::Idle;
            outcome.channel_phase = Some(ChannelPhase::Idle);
        }
        self.push_audit(format!("通道 {} 执行手动重置", channel));
        Ok(outcome)
    }

    pub fn reset_all(&mut self, timestamp_us: u64) -> Result<ProcessOutcome, NrpnError> {
        self.check_timestamp(timestamp_us)?;
        let mut outcome = ProcessOutcome::default();
        for ch in 0u8..=15u8 {
            if let Some(state) = self.channels.get_mut(&ch) {
                if state.has_pending_state() {
                    state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                    outcome.discarded.push(DiscardedEvent {
                        channel: ch,
                        address: state.active_address,
                        partial_msb: state.pending_data_msb,
                        partial_lsb: state.pending_data_lsb,
                        timestamp_us,
                        reason: DiscardReason::ChannelManualReset,
                        detail: format!("全局重置，通道 {} 已清理挂起状态", ch),
                    });
                }
                state.clear_address_bytes();
                state.clear_pending_data();
                state.active_address = None;
                state.last_activity_us = timestamp_us;
                state.phase = ChannelPhase::Idle;
            }
        }
        self.push_audit("已执行全通道（0 至 15）状态机重置".to_string());
        Ok(outcome)
    }

    pub fn snapshot_fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        for (ch, state) in &self.channels {
            hash = fnv1a_byte(hash, *ch);
            hash = fnv1a_byte(hash, state.phase as u8);
            hash = fnv1a_u64(hash, state.stats.emitted_count);
            hash = fnv1a_u64(hash, state.stats.discarded_count);
            hash = fnv1a_u64(hash, state.stats.null_reset_count);
            for (addr, val) in &state.stats.last_committed_values {
                hash = fnv1a_byte(hash, addr.kind as u8);
                hash = fnv1a_byte(hash, addr.msb);
                hash = fnv1a_byte(hash, addr.lsb);
                hash = fnv1a_u64(hash, *val as u64);
            }
        }
        format!("nrpn14-v1:{:016x}", hash)
    }

    fn effective_policy(&self, channel: u8) -> TimeoutPolicy {
        self.channel_overrides
            .get(&channel)
            .copied()
            .unwrap_or(self.default_policy)
    }

    fn effective_commit_mode(
        &self,
        channel: u8,
        address: ParameterAddress,
        policy: TimeoutPolicy,
    ) -> DeviceCommitMode {
        self.address_overrides
            .get(&(channel, address))
            .copied()
            .unwrap_or(policy.commit_mode)
    }

    fn check_timestamp(&mut self, timestamp_us: u64) -> Result<(), NrpnError> {
        if self.has_seen_timestamp && timestamp_us < self.last_timestamp_us {
            return Err(NrpnError::NonMonotonicTimestamp {
                previous_us: self.last_timestamp_us,
                current_us: timestamp_us,
            });
        }
        self.has_seen_timestamp = true;
        self.last_timestamp_us = timestamp_us;
        Ok(())
    }

    fn get_channel(&self, channel: u8) -> Result<&ChannelState, NrpnError> {
        validate_channel(channel)?;
        self.channels
            .get(&channel)
            .ok_or(NrpnError::InvalidChannel(channel))
    }

    fn push_audit(&mut self, entry: String) {
        let cap = self.default_policy.max_audit_entries;
        if self.audit_log.len() >= cap {
            let overflow = self.audit_log.len().saturating_sub(cap).saturating_add(1);
            self.audit_log.drain(0..overflow.min(self.audit_log.len()));
        }
        self.audit_log.push(entry);
    }

    fn flush_channel_timeouts(&mut self, channel: u8, now_us: u64) -> ProcessOutcome {
        let policy = self.effective_policy(channel);
        let mut outcome = ProcessOutcome::default();
        let mut pending_emit: Option<(ParameterAddress, u8, u8, CommitReason)> = None;
        let mut audit_msg: Option<String> = None;

        if let Some(state) = self.channels.get_mut(&channel) {
            if let Some(since_us) = state.pending_data_since_us
                && now_us.saturating_sub(since_us) >= policy.data_entry_timeout_us
            {
                if let Some(address) = state.active_address {
                    let mode = self
                        .address_overrides
                        .get(&(channel, address))
                        .copied()
                        .unwrap_or(policy.commit_mode);
                    match (state.pending_data_msb, state.pending_data_lsb) {
                        (Some(msb), None) => match mode {
                            DeviceCommitMode::MsbOnlyTimeoutCommit
                            | DeviceCommitMode::CoalesceWithFallbackCommit
                            | DeviceCommitMode::MsbOnlyImmediateCommit => {
                                let lsb = if policy.preserve_last_lsb_on_msb_only {
                                    state
                                        .stats
                                        .last_committed_values
                                        .get(&address)
                                        .map(|v| (v & 0x7f) as u8)
                                        .unwrap_or(0)
                                } else {
                                    0
                                };
                                pending_emit =
                                    Some((address, msb, lsb, CommitReason::MsbOnlyTimeout));
                                audit_msg = Some(format!(
                                    "通道 {} 参数 {}({}:{}) 仅高字节超时提交（高={}，低={}）",
                                    channel,
                                    address.kind().label(),
                                    address.msb(),
                                    address.lsb(),
                                    msb,
                                    lsb
                                ));
                            }
                            DeviceCommitMode::StrictBothBytes => {
                                state.stats.discarded_count =
                                    state.stats.discarded_count.saturating_add(1);
                                outcome.discarded.push(DiscardedEvent {
                                    channel,
                                    address: Some(address),
                                    partial_msb: Some(msb),
                                    partial_lsb: None,
                                    timestamp_us: now_us,
                                    reason: DiscardReason::IncompleteDataTimeout,
                                    detail: format!(
                                        "通道 {} 等待低字节超时（{} 微秒），已丢弃不完整高字节 {}",
                                        channel, policy.data_entry_timeout_us, msb
                                    ),
                                });
                            }
                        },
                        (None, Some(lsb)) => {
                            state.stats.discarded_count =
                                state.stats.discarded_count.saturating_add(1);
                            outcome.discarded.push(DiscardedEvent {
                                channel,
                                address: Some(address),
                                partial_msb: None,
                                partial_lsb: Some(lsb),
                                timestamp_us: now_us,
                                reason: DiscardReason::OrphanLsbTimeout,
                                detail: format!(
                                    "通道 {} 等待高字节超时，已丢弃孤立低字节 {}",
                                    channel, lsb
                                ),
                            });
                        }
                        _ => {}
                    }
                }
                state.clear_pending_data();
                state.phase = if state.active_address.is_some() {
                    ChannelPhase::ActiveReady
                } else {
                    ChannelPhase::Idle
                };
            }

            if let Some((address, msb, lsb, reason)) = pending_emit {
                let value = compose_u14(msb, lsb);
                state.stats.emitted_count = state.stats.emitted_count.saturating_add(1);
                state.stats.timeout_commit_count =
                    state.stats.timeout_commit_count.saturating_add(1);
                state.stats.last_committed_values.insert(address, value);
                outcome.emitted.push(EmittedParameter {
                    channel,
                    address,
                    value,
                    msb,
                    lsb,
                    normalized: (value as f64) / 16383.0,
                    timestamp_us: now_us,
                    reason,
                });
            }

            if let Some(sel_since_us) = state.selection_since_us
                && state.active_address.is_none()
                && now_us.saturating_sub(sel_since_us) >= policy.selection_timeout_us
            {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: None,
                    partial_msb: None,
                    partial_lsb: None,
                    timestamp_us: now_us,
                    reason: DiscardReason::SelectionTimeout,
                    detail: format!(
                        "通道 {} 选址超时（{} 微秒），已丢弃不完整地址字节",
                        channel, policy.selection_timeout_us
                    ),
                });
                state.clear_address_bytes();
                state.phase = ChannelPhase::Idle;
            }
        }

        if let Some(msg) = audit_msg {
            self.push_audit(msg);
        }

        outcome
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_address_byte(
        &mut self,
        channel: u8,
        kind: ParameterKind,
        is_msb: bool,
        value: u8,
        ts: u64,
        policy: TimeoutPolicy,
        outcome: &mut ProcessOutcome,
    ) {
        let mut flush_emit: Option<(ParameterAddress, u8, u8, CommitReason)> = None;
        let mut null_audit: Option<String> = None;

        if let Some(state) = self.channels.get_mut(&channel) {
            if let Some(pending_msb) = state.pending_data_msb
                && state.pending_data_lsb.is_none()
                && let Some(prev_addr) = state.active_address
            {
                let prev_mode = self
                    .address_overrides
                    .get(&(channel, prev_addr))
                    .copied()
                    .unwrap_or(policy.commit_mode);
                match prev_mode {
                    DeviceCommitMode::MsbOnlyTimeoutCommit
                    | DeviceCommitMode::CoalesceWithFallbackCommit
                    | DeviceCommitMode::MsbOnlyImmediateCommit => {
                        let lsb = if policy.preserve_last_lsb_on_msb_only {
                            state
                                .stats
                                .last_committed_values
                                .get(&prev_addr)
                                .map(|v| (v & 0x7f) as u8)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        flush_emit = Some((
                            prev_addr,
                            pending_msb,
                            lsb,
                            CommitReason::AddressSwitchFlush,
                        ));
                    }
                    DeviceCommitMode::StrictBothBytes => {
                        state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                        outcome.discarded.push(DiscardedEvent {
                            channel,
                            address: Some(prev_addr),
                            partial_msb: Some(pending_msb),
                            partial_lsb: None,
                            timestamp_us: ts,
                            reason: DiscardReason::AddressSwitchedBeforeComplete,
                            detail: format!(
                                "通道 {} 未收齐低字节即切换地址，已丢弃高字节 {}",
                                channel, pending_msb
                            ),
                        });
                    }
                }
                state.clear_pending_data();
            } else if let Some(pending_lsb) = state.pending_data_lsb {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: state.active_address,
                    partial_msb: state.pending_data_msb,
                    partial_lsb: Some(pending_lsb),
                    timestamp_us: ts,
                    reason: DiscardReason::AddressSwitchedBeforeComplete,
                    detail: format!(
                        "通道 {} 未收齐高字节即切换地址，已丢弃低字节 {}",
                        channel, pending_lsb
                    ),
                });
                state.clear_pending_data();
            }

            if let Some((addr, msb, lsb, reason)) = flush_emit {
                let composed = compose_u14(msb, lsb);
                state.stats.emitted_count = state.stats.emitted_count.saturating_add(1);
                state.stats.last_committed_values.insert(addr, composed);
                outcome.emitted.push(EmittedParameter {
                    channel,
                    address: addr,
                    value: composed,
                    msb,
                    lsb,
                    normalized: (composed as f64) / 16383.0,
                    timestamp_us: ts,
                    reason,
                });
            }

            if let Some(prev_kind) = state.selecting_kind
                && prev_kind != kind
            {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: state.active_address,
                    partial_msb: None,
                    partial_lsb: None,
                    timestamp_us: ts,
                    reason: DiscardReason::ParameterTypeSwitched,
                    detail: format!(
                        "通道 {} 从 {} 切换至 {}，已清理旧选址缓存",
                        channel,
                        prev_kind.label(),
                        kind.label()
                    ),
                });
                state.clear_address_bytes();
            }

            state.selecting_kind = Some(kind);
            state.selection_since_us = Some(ts);
            state.last_activity_us = ts;

            let (msb_opt, lsb_opt) = match kind {
                ParameterKind::Nrpn => {
                    if is_msb {
                        state.nrpn_msb = Some(value);
                    } else {
                        state.nrpn_lsb = Some(value);
                    }
                    (state.nrpn_msb, state.nrpn_lsb)
                }
                ParameterKind::Rpn => {
                    if is_msb {
                        state.rpn_msb = Some(value);
                    } else {
                        state.rpn_lsb = Some(value);
                    }
                    (state.rpn_msb, state.rpn_lsb)
                }
            };

            if let (Some(msb), Some(lsb)) = (msb_opt, lsb_opt) {
                let candidate = ParameterAddress { kind, msb, lsb };
                if candidate.is_null_function() {
                    state.stats.null_reset_count = state.stats.null_reset_count.saturating_add(1);
                    outcome.null_reset_triggered = true;
                    outcome.discarded.push(DiscardedEvent {
                        channel,
                        address: state.active_address,
                        partial_msb: state.pending_data_msb,
                        partial_lsb: state.pending_data_lsb,
                        timestamp_us: ts,
                        reason: DiscardReason::NullFunctionReset,
                        detail: format!(
                            "通道 {} 收到 {} 空功能（127/127），已重置当前选址防止误触",
                            channel,
                            kind.label()
                        ),
                    });
                    state.active_address = None;
                    state.clear_pending_data();
                    state.clear_address_bytes();
                    state.phase = if policy.auto_reset_after_null {
                        ChannelPhase::Idle
                    } else {
                        ChannelPhase::NullLocked
                    };
                    null_audit = Some(format!(
                        "通道 {} 触发 {} 空功能（127/127）重置",
                        channel,
                        kind.label()
                    ));
                } else {
                    state.active_address = Some(candidate);
                    state.selection_since_us = None;
                    state.phase = ChannelPhase::ActiveReady;
                }
            } else {
                state.active_address = None;
                state.phase = ChannelPhase::SelectingAddress;
            }
        }

        if let Some(msg) = null_audit {
            self.push_audit(msg);
        }
    }

    fn handle_data_entry_msb(
        &mut self,
        channel: u8,
        value: u8,
        ts: u64,
        policy: TimeoutPolicy,
        outcome: &mut ProcessOutcome,
    ) {
        let mut emit_info: Option<(ParameterAddress, u8, u8, CommitReason)> = None;
        if let Some(state) = self.channels.get_mut(&channel) {
            state.last_activity_us = ts;
            let Some(address) = state.active_address else {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: None,
                    partial_msb: Some(value),
                    partial_lsb: None,
                    timestamp_us: ts,
                    reason: DiscardReason::OrphanDataEntry,
                    detail: format!(
                        "通道 {} 无有效选址，已丢弃孤立数据高字节 {}",
                        channel, value
                    ),
                });
                return;
            };

            let mode = self
                .address_overrides
                .get(&(channel, address))
                .copied()
                .unwrap_or(policy.commit_mode);

            if mode == DeviceCommitMode::MsbOnlyImmediateCommit {
                let lsb = if policy.preserve_last_lsb_on_msb_only {
                    state
                        .stats
                        .last_committed_values
                        .get(&address)
                        .map(|v| (v & 0x7f) as u8)
                        .unwrap_or(0)
                } else {
                    0
                };
                state.clear_pending_data();
                state.phase = ChannelPhase::ActiveReady;
                emit_info = Some((address, value, lsb, CommitReason::MsbOnlyImmediate));
            } else if let Some(lsb) = state.pending_data_lsb {
                state.clear_pending_data();
                state.phase = ChannelPhase::ActiveReady;
                emit_info = Some((address, value, lsb, CommitReason::CompleteLsbMsb));
            } else {
                state.pending_data_msb = Some(value);
                state.pending_data_since_us = Some(ts);
                state.phase = ChannelPhase::AwaitingDataLsb;
            }

            if let Some((addr, msb, lsb, reason)) = emit_info {
                let composed = compose_u14(msb, lsb);
                state.stats.emitted_count = state.stats.emitted_count.saturating_add(1);
                state.stats.last_committed_values.insert(addr, composed);
                outcome.emitted.push(EmittedParameter {
                    channel,
                    address: addr,
                    value: composed,
                    msb,
                    lsb,
                    normalized: (composed as f64) / 16383.0,
                    timestamp_us: ts,
                    reason,
                });
            }
        }
    }

    fn handle_data_entry_lsb(
        &mut self,
        channel: u8,
        value: u8,
        ts: u64,
        policy: TimeoutPolicy,
        outcome: &mut ProcessOutcome,
    ) {
        let mut emit_info: Option<(ParameterAddress, u8, u8, CommitReason)> = None;
        if let Some(state) = self.channels.get_mut(&channel) {
            state.last_activity_us = ts;
            let Some(address) = state.active_address else {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: None,
                    partial_msb: None,
                    partial_lsb: Some(value),
                    timestamp_us: ts,
                    reason: DiscardReason::OrphanDataEntry,
                    detail: format!(
                        "通道 {} 无有效选址，已丢弃孤立数据低字节 {}",
                        channel, value
                    ),
                });
                return;
            };

            let mode = self
                .address_overrides
                .get(&(channel, address))
                .copied()
                .unwrap_or(policy.commit_mode);

            if mode == DeviceCommitMode::MsbOnlyImmediateCommit {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: Some(address),
                    partial_msb: None,
                    partial_lsb: Some(value),
                    timestamp_us: ts,
                    reason: DiscardReason::OrphanDataEntry,
                    detail: format!(
                        "通道 {} 目标参数为仅高字节模式，已忽略低字节 {}",
                        channel, value
                    ),
                });
                return;
            }

            if let Some(msb) = state.pending_data_msb {
                state.clear_pending_data();
                state.phase = ChannelPhase::ActiveReady;
                emit_info = Some((address, msb, value, CommitReason::CompleteMsbLsb));
            } else {
                state.pending_data_lsb = Some(value);
                state.pending_data_since_us = Some(ts);
                state.phase = ChannelPhase::AwaitingDataMsb;
            }

            if let Some((addr, msb, lsb, reason)) = emit_info {
                let composed = compose_u14(msb, lsb);
                state.stats.emitted_count = state.stats.emitted_count.saturating_add(1);
                state.stats.last_committed_values.insert(addr, composed);
                outcome.emitted.push(EmittedParameter {
                    channel,
                    address: addr,
                    value: composed,
                    msb,
                    lsb,
                    normalized: (composed as f64) / 16383.0,
                    timestamp_us: ts,
                    reason,
                });
            }
        }
    }

    fn handle_inc_dec(
        &mut self,
        channel: u8,
        is_increment: bool,
        value: u8,
        ts: u64,
        policy: TimeoutPolicy,
        outcome: &mut ProcessOutcome,
    ) {
        if let Some(state) = self.channels.get_mut(&channel) {
            state.last_activity_us = ts;
            let Some(address) = state.active_address else {
                state.stats.discarded_count = state.stats.discarded_count.saturating_add(1);
                outcome.discarded.push(DiscardedEvent {
                    channel,
                    address: None,
                    partial_msb: None,
                    partial_lsb: None,
                    timestamp_us: ts,
                    reason: DiscardReason::OrphanIncDec,
                    detail: format!(
                        "通道 {} 无有效选址，已丢弃孤立{}指令",
                        channel,
                        if is_increment { "递增" } else { "递减" }
                    ),
                });
                return;
            };

            let step: i32 = match policy.inc_dec_mode {
                IncDecStepMode::OneStep => 1,
                IncDecStepMode::MultiplyByValue => {
                    if value == 0 {
                        1
                    } else {
                        value as i32
                    }
                }
                IncDecStepMode::MsbCoarse => 128,
            };

            let current = state
                .stats
                .last_committed_values
                .get(&address)
                .copied()
                .unwrap_or(0) as i32;
            let next_raw = if is_increment {
                current.saturating_add(step)
            } else {
                current.saturating_sub(step)
            };
            let next_val = if policy.clamp_inc_dec {
                next_raw.clamp(0, 16383) as u16
            } else if !(0..=16383).contains(&next_raw) {
                return;
            } else {
                next_raw as u16
            };

            let msb = ((next_val >> 7) & 0x7f) as u8;
            let lsb = (next_val & 0x7f) as u8;
            state.clear_pending_data();
            state.phase = ChannelPhase::ActiveReady;
            state.stats.emitted_count = state.stats.emitted_count.saturating_add(1);
            state.stats.inc_dec_count = state.stats.inc_dec_count.saturating_add(1);
            state.stats.last_committed_values.insert(address, next_val);

            outcome.emitted.push(EmittedParameter {
                channel,
                address,
                value: next_val,
                msb,
                lsb,
                normalized: (next_val as f64) / 16383.0,
                timestamp_us: ts,
                reason: if is_increment {
                    CommitReason::DataIncrement
                } else {
                    CommitReason::DataDecrement
                },
            });
        }
    }

    pub fn effective_commit_mode_for(
        &self,
        channel: u8,
        address: ParameterAddress,
    ) -> Result<DeviceCommitMode, NrpnError> {
        validate_channel(channel)?;
        let policy = self.effective_policy(channel);
        Ok(self.effective_commit_mode(channel, address, policy))
    }
}

fn validate_channel(channel: u8) -> Result<(), NrpnError> {
    if channel > 15 {
        return Err(NrpnError::InvalidChannel(channel));
    }
    Ok(())
}

fn compose_u14(msb: u8, lsb: u8) -> u16 {
    (((msb & 0x7f) as u16) << 7) | ((lsb & 0x7f) as u16)
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    let mixed = hash ^ (byte as u64);
    mixed.wrapping_mul(0x100000001b3)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for shift in 0..8 {
        hash = fnv1a_byte(hash, ((value >> (shift * 8)) & 0xff) as u8);
    }
    hash
}

#[cfg(test)]
mod tests;
