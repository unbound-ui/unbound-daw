use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INCREMENT: u8 = 96;
const CC_DATA_DECREMENT: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const NULL_PARAM_BYTE: u8 = 127;
const MAX_7BIT: u8 = 127;
const MAX_14BIT: u16 = 16383;
const MAX_CHANNEL: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParamKind {
    Rpn,
    Nrpn,
}

impl ParamKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rpn => "RPN",
            Self::Nrpn => "NRPN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamAddress {
    pub kind: ParamKind,
    pub msb: u8,
    pub lsb: u8,
}

impl ParamAddress {
    pub fn new(kind: ParamKind, msb: u8, lsb: u8) -> Result<Self, CoalescerError> {
        if msb > MAX_7BIT {
            let cc = match kind {
                ParamKind::Rpn => CC_RPN_MSB,
                ParamKind::Nrpn => CC_NRPN_MSB,
            };
            return Err(CoalescerError::InvalidSevenBitValue { cc, value: msb });
        }
        if lsb > MAX_7BIT {
            let cc = match kind {
                ParamKind::Rpn => CC_RPN_LSB,
                ParamKind::Nrpn => CC_NRPN_LSB,
            };
            return Err(CoalescerError::InvalidSevenBitValue { cc, value: lsb });
        }
        Ok(Self { kind, msb, lsb })
    }

    pub fn to_u16(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn is_null_reset(self) -> bool {
        self.msb == NULL_PARAM_BYTE && self.lsb == NULL_PARAM_BYTE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescerConfig {
    pub addr_timeout_ns: u64,
    pub data_timeout_ns: u64,
    pub emit_on_msb_only: bool,
    pub require_full_address_pair: bool,
    pub step_size: u16,
    pub active_timeout_ns: u64,
    pub max_pending_channels: usize,
    pub reject_non_monotonic: bool,
}

impl CoalescerConfig {
    pub fn default_strict() -> Self {
        Self {
            addr_timeout_ns: 50_000_000,
            data_timeout_ns: 50_000_000,
            emit_on_msb_only: false,
            require_full_address_pair: true,
            step_size: 1,
            active_timeout_ns: 0,
            max_pending_channels: 16,
            reject_non_monotonic: false,
        }
    }

    pub fn validate(&self) -> Result<(), CoalescerError> {
        if self.addr_timeout_ns == 0 {
            return Err(CoalescerError::InvalidConfig {
                message: "地址重组超时阈值必须大于零".to_owned(),
            });
        }
        if self.data_timeout_ns == 0 {
            return Err(CoalescerError::InvalidConfig {
                message: "数据重组超时阈值必须大于零".to_owned(),
            });
        }
        if self.step_size == 0 || self.step_size > MAX_14BIT {
            return Err(CoalescerError::InvalidConfig {
                message: "数据步进大小必须在 1 到 16383 之间".to_owned(),
            });
        }
        if self.max_pending_channels == 0 || self.max_pending_channels > 16 {
            return Err(CoalescerError::InvalidConfig {
                message: "最大追踪通道数必须在 1 到 16 之间".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoalescerError {
    InvalidChannel { channel: u8 },
    InvalidSevenBitValue { cc: u8, value: u8 },
    InvalidConfig { message: String },
    NonMonotonicTimestamp { previous_ns: u64, current_ns: u64 },
    ChannelCapacityExceeded { limit: usize },
}

impl fmt::Display for CoalescerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道编号: {channel}，有效范围为 0 到 15")
            }
            Self::InvalidSevenBitValue { cc, value } => {
                write!(f, "CC {cc} 的数值 {value} 超出 7-bit 有效范围 0 到 127")
            }
            Self::InvalidConfig { message } => write!(f, "重组器配置无效: {message}"),
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => write!(
                f,
                "时间戳倒退失序: 上一帧 {previous_ns} ns，当前帧 {current_ns} ns"
            ),
            Self::ChannelCapacityExceeded { limit } => {
                write!(f, "待处理通道数量超出上限: {limit}")
            }
        }
    }
}

impl Error for CoalescerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcMessage {
    pub channel: u8,
    pub cc: u8,
    pub value: u8,
    pub timestamp_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitReason {
    FullPair,
    MsbOnlyFlush,
    DataIncrement,
    DataDecrement,
    NullReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamEvent {
    pub channel: u8,
    pub address: ParamAddress,
    pub value_14bit: u16,
    pub msb: u8,
    pub lsb: u8,
    pub reason: EmitReason,
    pub timestamp_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SanitizeEventKind {
    AddressTimeout,
    DataTimeout,
    IncompleteAddressOverwritten,
    OrphanDataEntry,
    OutOfOrderTimestamp,
    OutOfOrderDataLsb,
    NullParamDeselect,
    NonParamCcPassedThrough,
    InvalidStepIgnored,
    ActiveParamExpired,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizeRecord {
    pub channel: u8,
    pub kind: SanitizeEventKind,
    pub detail: String,
    pub timestamp_ns: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoalescerStats {
    pub total_cc_received: u64,
    pub emitted_events: u64,
    pub dropped_orphans: u64,
    pub address_timeouts: u64,
    pub data_timeouts: u64,
    pub out_of_order_events: u64,
    pub null_resets: u64,
    pub increments: u64,
    pub decrements: u64,
    pub passthrough_cc: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessOutcome {
    pub emitted: Vec<ParamEvent>,
    pub sanitized: Vec<SanitizeRecord>,
    pub passthrough: Vec<CcMessage>,
}

impl ProcessOutcome {
    pub fn extend(&mut self, other: Self) {
        self.emitted.extend(other.emitted);
        self.sanitized.extend(other.sanitized);
        self.passthrough.extend(other.passthrough);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingByte {
    value: u8,
    timestamp_ns: u64,
}

#[derive(Debug, Clone, Default)]
struct ChannelState {
    pending_addr_kind: Option<ParamKind>,
    pending_addr_msb: Option<PendingByte>,
    pending_addr_lsb: Option<PendingByte>,
    active_address: Option<ParamAddress>,
    last_activity_ns: u64,
    pending_data_msb: Option<PendingByte>,
    last_values: BTreeMap<ParamAddress, u16>,
}

impl ChannelState {
    fn clear_pending_address(&mut self) {
        self.pending_addr_kind = None;
        self.pending_addr_msb = None;
        self.pending_addr_lsb = None;
    }

    fn has_pending_address(&self) -> bool {
        self.pending_addr_msb.is_some() || self.pending_addr_lsb.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct NrpnRpnCoalescer {
    config: CoalescerConfig,
    channels: BTreeMap<u8, ChannelState>,
    last_timestamp_ns: Option<u64>,
    stats: CoalescerStats,
}

impl NrpnRpnCoalescer {
    pub fn new(config: CoalescerConfig) -> Result<Self, CoalescerError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            last_timestamp_ns: None,
            stats: CoalescerStats::default(),
        })
    }

    pub fn config(&self) -> &CoalescerConfig {
        &self.config
    }

    pub fn stats(&self) -> &CoalescerStats {
        &self.stats
    }

    pub fn active_address(&self, channel: u8) -> Option<ParamAddress> {
        self.channels
            .get(&channel)
            .and_then(|state| state.active_address)
    }

    pub fn last_value(&self, channel: u8, address: ParamAddress) -> Option<u16> {
        self.channels
            .get(&channel)
            .and_then(|state| state.last_values.get(&address).copied())
    }

    pub fn tracked_channels(&self) -> BTreeSet<u8> {
        self.channels.keys().copied().collect()
    }

    pub fn reset(&mut self) {
        self.channels.clear();
        self.last_timestamp_ns = None;
        self.stats = CoalescerStats::default();
    }

    pub fn reset_channel(&mut self, channel: u8) {
        self.channels.remove(&channel);
    }

    pub fn process_batch(&mut self, msgs: &[CcMessage]) -> Result<ProcessOutcome, CoalescerError> {
        let mut combined = ProcessOutcome::default();
        for msg in msgs {
            let step = self.process_cc(*msg)?;
            combined.extend(step);
        }
        Ok(combined)
    }

    pub fn flush_timeouts(&mut self, now_ns: u64) -> ProcessOutcome {
        let mut outcome = ProcessOutcome::default();
        let channel_ids: Vec<u8> = self.channels.keys().copied().collect();
        for channel in channel_ids {
            self.flush_channel_timeouts(channel, now_ns, &mut outcome);
        }
        outcome
    }

    pub fn process_cc(&mut self, msg: CcMessage) -> Result<ProcessOutcome, CoalescerError> {
        validate_message(msg)?;
        let mut outcome = ProcessOutcome::default();

        if let Some(prev_ts) = self.last_timestamp_ns
            && msg.timestamp_ns < prev_ts
        {
            self.stats.out_of_order_events += 1;
            if self.config.reject_non_monotonic {
                return Err(CoalescerError::NonMonotonicTimestamp {
                    previous_ns: prev_ts,
                    current_ns: msg.timestamp_ns,
                });
            }
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OutOfOrderTimestamp,
                detail: format!(
                    "收到倒序时间戳 {} ns，早于上一帧 {} ns，已按乱序清洗忽略",
                    msg.timestamp_ns, prev_ts
                ),
                timestamp_ns: msg.timestamp_ns,
            });
            return Ok(outcome);
        }

        self.last_timestamp_ns = Some(msg.timestamp_ns);
        self.stats.total_cc_received += 1;

        if !self.channels.contains_key(&msg.channel)
            && self.channels.len() >= self.config.max_pending_channels
        {
            return Err(CoalescerError::ChannelCapacityExceeded {
                limit: self.config.max_pending_channels,
            });
        }

        self.flush_channel_timeouts(msg.channel, msg.timestamp_ns, &mut outcome);

        match msg.cc {
            CC_NRPN_MSB => {
                self.handle_addr_byte(msg, ParamKind::Nrpn, true, &mut outcome);
            }
            CC_NRPN_LSB => {
                self.handle_addr_byte(msg, ParamKind::Nrpn, false, &mut outcome);
            }
            CC_RPN_MSB => {
                self.handle_addr_byte(msg, ParamKind::Rpn, true, &mut outcome);
            }
            CC_RPN_LSB => {
                self.handle_addr_byte(msg, ParamKind::Rpn, false, &mut outcome);
            }
            CC_DATA_ENTRY_MSB => {
                self.handle_data_msb(msg, &mut outcome);
            }
            CC_DATA_ENTRY_LSB => {
                self.handle_data_lsb(msg, &mut outcome);
            }
            CC_DATA_INCREMENT => {
                self.handle_data_step(msg, true, &mut outcome);
            }
            CC_DATA_DECREMENT => {
                self.handle_data_step(msg, false, &mut outcome);
            }
            _ => {
                self.stats.passthrough_cc += 1;
                outcome.passthrough.push(msg);
                outcome.sanitized.push(SanitizeRecord {
                    channel: msg.channel,
                    kind: SanitizeEventKind::NonParamCcPassedThrough,
                    detail: format!("非参数控制 CC {} 已原样透传", msg.cc),
                    timestamp_ns: msg.timestamp_ns,
                });
            }
        }

        Ok(outcome)
    }

    fn flush_channel_timeouts(&mut self, channel: u8, now_ns: u64, outcome: &mut ProcessOutcome) {
        let Some(state) = self.channels.get_mut(&channel) else {
            return;
        };

        if let Some(pending) = state.pending_addr_msb
            && now_ns.saturating_sub(pending.timestamp_ns) > self.config.addr_timeout_ns
        {
            state.clear_pending_address();
            self.stats.address_timeouts += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel,
                kind: SanitizeEventKind::AddressTimeout,
                detail: "参数地址 MSB 等待 LSB 超时，已丢弃半包".to_owned(),
                timestamp_ns: now_ns,
            });
        }

        if let Some(pending) = state.pending_addr_lsb
            && now_ns.saturating_sub(pending.timestamp_ns) > self.config.addr_timeout_ns
        {
            state.clear_pending_address();
            self.stats.address_timeouts += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel,
                kind: SanitizeEventKind::AddressTimeout,
                detail: "参数地址 LSB 等待 MSB 超时，已丢弃半包".to_owned(),
                timestamp_ns: now_ns,
            });
        }

        if let Some(pending) = state.pending_data_msb
            && now_ns.saturating_sub(pending.timestamp_ns) > self.config.data_timeout_ns
        {
            state.pending_data_msb = None;
            if let Some(address) = state.active_address {
                let value_14bit = u16::from(pending.value) << 7;
                state.last_values.insert(address, value_14bit);
                self.stats.data_timeouts += 1;
                self.stats.emitted_events += 1;
                outcome.sanitized.push(SanitizeRecord {
                    channel,
                    kind: SanitizeEventKind::DataTimeout,
                    detail: "数据 MSB 等待 LSB 超时，已按粗调值落盘发射".to_owned(),
                    timestamp_ns: now_ns,
                });
                outcome.emitted.push(ParamEvent {
                    channel,
                    address,
                    value_14bit,
                    msb: pending.value,
                    lsb: 0,
                    reason: EmitReason::MsbOnlyFlush,
                    timestamp_ns: now_ns,
                });
            } else {
                self.stats.data_timeouts += 1;
                self.stats.dropped_orphans += 1;
                outcome.sanitized.push(SanitizeRecord {
                    channel,
                    kind: SanitizeEventKind::DataTimeout,
                    detail: "无激活地址的孤立数据 MSB 超时丢弃".to_owned(),
                    timestamp_ns: now_ns,
                });
            }
        }

        if self.config.active_timeout_ns > 0
            && state.active_address.is_some()
            && now_ns.saturating_sub(state.last_activity_ns) > self.config.active_timeout_ns
        {
            state.active_address = None;
            state.pending_data_msb = None;
            outcome.sanitized.push(SanitizeRecord {
                channel,
                kind: SanitizeEventKind::ActiveParamExpired,
                detail: "当前激活的参数地址因空闲超时已自动取消选择".to_owned(),
                timestamp_ns: now_ns,
            });
        }
    }

    fn handle_addr_byte(
        &mut self,
        msg: CcMessage,
        kind: ParamKind,
        is_msb: bool,
        outcome: &mut ProcessOutcome,
    ) {
        let state = self.channels.entry(msg.channel).or_default();

        if let Some(prev_kind) = state.pending_addr_kind
            && prev_kind != kind
            && state.has_pending_address()
        {
            state.clear_pending_address();
            self.stats.out_of_order_events += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::IncompleteAddressOverwritten,
                detail: format!(
                    "未完成的 {} 地址被新的 {} 地址打断覆盖",
                    prev_kind.label(),
                    kind.label()
                ),
                timestamp_ns: msg.timestamp_ns,
            });
        }

        let byte = PendingByte {
            value: msg.value,
            timestamp_ns: msg.timestamp_ns,
        };

        if is_msb {
            if state.pending_addr_msb.is_some() {
                state.clear_pending_address();
                self.stats.out_of_order_events += 1;
                outcome.sanitized.push(SanitizeRecord {
                    channel: msg.channel,
                    kind: SanitizeEventKind::IncompleteAddressOverwritten,
                    detail: format!("重复收到 {} MSB，前序半包已被覆盖", kind.label()),
                    timestamp_ns: msg.timestamp_ns,
                });
            }
            state.pending_addr_msb = Some(byte);
        } else {
            if state.pending_addr_lsb.is_some() {
                state.clear_pending_address();
                self.stats.out_of_order_events += 1;
                outcome.sanitized.push(SanitizeRecord {
                    channel: msg.channel,
                    kind: SanitizeEventKind::IncompleteAddressOverwritten,
                    detail: format!("重复收到 {} LSB，前序半包已被覆盖", kind.label()),
                    timestamp_ns: msg.timestamp_ns,
                });
            }
            state.pending_addr_lsb = Some(byte);
        }

        state.pending_addr_kind = Some(kind);
        state.last_activity_ns = msg.timestamp_ns;

        if let (Some(msb), Some(lsb)) = (state.pending_addr_msb, state.pending_addr_lsb) {
            state.clear_pending_address();
            state.pending_data_msb = None;
            let address = ParamAddress {
                kind,
                msb: msb.value,
                lsb: lsb.value,
            };
            if address.is_null_reset() {
                state.active_address = None;
                self.stats.null_resets += 1;
                self.stats.emitted_events += 1;
                outcome.sanitized.push(SanitizeRecord {
                    channel: msg.channel,
                    kind: SanitizeEventKind::NullParamDeselect,
                    detail: format!("收到 {} 空参数复位 (127, 127)", kind.label()),
                    timestamp_ns: msg.timestamp_ns,
                });
                outcome.emitted.push(ParamEvent {
                    channel: msg.channel,
                    address,
                    value_14bit: 0,
                    msb: 0,
                    lsb: 0,
                    reason: EmitReason::NullReset,
                    timestamp_ns: msg.timestamp_ns,
                });
            } else {
                state.active_address = Some(address);
            }
        }
    }

    fn handle_data_msb(&mut self, msg: CcMessage, outcome: &mut ProcessOutcome) {
        let state = self.channels.entry(msg.channel).or_default();

        if self.config.require_full_address_pair && state.has_pending_address() {
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OrphanDataEntry,
                detail: "参数地址半包尚未收齐，数据 MSB 被孤立丢弃".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        }

        let Some(address) = state.active_address else {
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OrphanDataEntry,
                detail: "当前无激活参数地址，数据 MSB 被孤立丢弃".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        };

        if let Some(prev_msb) = state.pending_data_msb.take() {
            let value_14bit = u16::from(prev_msb.value) << 7;
            state.last_values.insert(address, value_14bit);
            self.stats.emitted_events += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::DataTimeout,
                detail: "连续收到数据 MSB，前序未配对粗调值已先落盘发射".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            outcome.emitted.push(ParamEvent {
                channel: msg.channel,
                address,
                value_14bit,
                msb: prev_msb.value,
                lsb: 0,
                reason: EmitReason::MsbOnlyFlush,
                timestamp_ns: msg.timestamp_ns,
            });
        }

        state.last_activity_ns = msg.timestamp_ns;

        if self.config.emit_on_msb_only {
            let value_14bit = u16::from(msg.value) << 7;
            state.last_values.insert(address, value_14bit);
            state.pending_data_msb = Some(PendingByte {
                value: msg.value,
                timestamp_ns: msg.timestamp_ns,
            });
            self.stats.emitted_events += 1;
            outcome.emitted.push(ParamEvent {
                channel: msg.channel,
                address,
                value_14bit,
                msb: msg.value,
                lsb: 0,
                reason: EmitReason::MsbOnlyFlush,
                timestamp_ns: msg.timestamp_ns,
            });
        } else {
            state.pending_data_msb = Some(PendingByte {
                value: msg.value,
                timestamp_ns: msg.timestamp_ns,
            });
        }
    }

    fn handle_data_lsb(&mut self, msg: CcMessage, outcome: &mut ProcessOutcome) {
        let state = self.channels.entry(msg.channel).or_default();

        if self.config.require_full_address_pair && state.has_pending_address() {
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OrphanDataEntry,
                detail: "参数地址半包尚未收齐，数据 LSB 被孤立丢弃".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        }

        let Some(address) = state.active_address else {
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OrphanDataEntry,
                detail: "当前无激活参数地址，数据 LSB 被孤立丢弃".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        };

        let Some(msb) = state.pending_data_msb.take() else {
            self.stats.out_of_order_events += 1;
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::OutOfOrderDataLsb,
                detail: "未先收到数据 MSB 即收到数据 LSB，已按失序清洗丢弃".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        };

        let value_14bit = combine_14bit(msb.value, msg.value);
        state.last_values.insert(address, value_14bit);
        state.last_activity_ns = msg.timestamp_ns;
        self.stats.emitted_events += 1;
        outcome.emitted.push(ParamEvent {
            channel: msg.channel,
            address,
            value_14bit,
            msb: msb.value,
            lsb: msg.value,
            reason: EmitReason::FullPair,
            timestamp_ns: msg.timestamp_ns,
        });
    }

    fn handle_data_step(&mut self, msg: CcMessage, is_inc: bool, outcome: &mut ProcessOutcome) {
        let state = self.channels.entry(msg.channel).or_default();

        let Some(address) = state.active_address else {
            self.stats.dropped_orphans += 1;
            outcome.sanitized.push(SanitizeRecord {
                channel: msg.channel,
                kind: SanitizeEventKind::InvalidStepIgnored,
                detail: "当前无激活参数地址，步进命令已忽略".to_owned(),
                timestamp_ns: msg.timestamp_ns,
            });
            return;
        };

        let delta = if msg.value == 0 {
            self.config.step_size
        } else {
            u16::from(msg.value)
        };

        let current = state.last_values.get(&address).copied().unwrap_or_default();
        let next = if is_inc {
            current.saturating_add(delta).min(MAX_14BIT)
        } else {
            current.saturating_sub(delta)
        };
        let (msb, lsb) = split_14bit(next);
        state.last_values.insert(address, next);
        state.last_activity_ns = msg.timestamp_ns;
        state.pending_data_msb = None;

        if is_inc {
            self.stats.increments += 1;
        } else {
            self.stats.decrements += 1;
        }
        self.stats.emitted_events += 1;

        outcome.emitted.push(ParamEvent {
            channel: msg.channel,
            address,
            value_14bit: next,
            msb,
            lsb,
            reason: if is_inc {
                EmitReason::DataIncrement
            } else {
                EmitReason::DataDecrement
            },
            timestamp_ns: msg.timestamp_ns,
        });
    }
}

pub fn combine_14bit(msb: u8, lsb: u8) -> u16 {
    ((u16::from(msb & MAX_7BIT)) << 7) | u16::from(lsb & MAX_7BIT)
}

pub fn split_14bit(value: u16) -> (u8, u8) {
    let clamped = value.min(MAX_14BIT);
    let msb = ((clamped >> 7) & u16::from(MAX_7BIT)) as u8;
    let lsb = (clamped & u16::from(MAX_7BIT)) as u8;
    (msb, lsb)
}

fn validate_message(msg: CcMessage) -> Result<(), CoalescerError> {
    if msg.channel > MAX_CHANNEL {
        return Err(CoalescerError::InvalidChannel {
            channel: msg.channel,
        });
    }
    if msg.value > MAX_7BIT {
        return Err(CoalescerError::InvalidSevenBitValue {
            cc: msg.cc,
            value: msg.value,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
