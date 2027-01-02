use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_DATA_INC: u8 = 96;
const CC_DATA_DEC: u8 = 97;
const CC_NRPN_LSB: u8 = 98;
const CC_NRPN_MSB: u8 = 99;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const NULL_DATA_BYTE: u8 = 127;
const MAX_DATA_BYTE: u8 = 127;
const MAX_14BIT_VALUE: u16 = 16_383;
const MAX_MIDI_CHANNEL: u8 = 15;
const DEFAULT_MAX_PAIR_GAP_TICKS: u64 = 960;
const DEFAULT_MAX_EVENTS: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterKind {
    Rpn,
    Nrpn,
}

impl ParameterKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Rpn => "RPN",
            Self::Nrpn => "NRPN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PairingPolicyKind {
    StrictMsbThenLsb,
    AllowLsbOnlyAfterMsb,
    AllowReversedPairWithinWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NrpnSpecConfig {
    pub policy: PairingPolicyKind,
    pub require_null_reset_at_end: bool,
    pub require_data_lsb: bool,
    pub allow_incremental_step: bool,
    pub max_pair_gap_ticks: u64,
    pub max_events: usize,
    pub reject_running_switch_without_null: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcEvent {
    pub sequence_index: usize,
    pub tick: u64,
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamAddress14 {
    pub kind: ParameterKind,
    pub msb: u8,
    pub lsb: u8,
}

impl ParamAddress14 {
    pub fn new(kind: ParameterKind, msb: u8, lsb: u8) -> Result<Self, NrpnPairError> {
        if msb > MAX_DATA_BYTE {
            return Err(NrpnPairError::DataByteOutOfRange {
                sequence_index: 0,
                controller: match kind {
                    ParameterKind::Rpn => CC_RPN_MSB,
                    ParameterKind::Nrpn => CC_NRPN_MSB,
                },
                value: msb,
            });
        }
        if lsb > MAX_DATA_BYTE {
            return Err(NrpnPairError::DataByteOutOfRange {
                sequence_index: 0,
                controller: match kind {
                    ParameterKind::Rpn => CC_RPN_LSB,
                    ParameterKind::Nrpn => CC_NRPN_LSB,
                },
                value: lsb,
            });
        }
        Ok(Self { kind, msb, lsb })
    }

    pub fn from_combined(kind: ParameterKind, combined: u16) -> Result<Self, NrpnPairError> {
        let (msb, lsb) = split_14bit(combined)?;
        Ok(Self { kind, msb, lsb })
    }

    pub fn combined(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }

    pub fn is_null(self) -> bool {
        self.msb == NULL_DATA_BYTE && self.lsb == NULL_DATA_BYTE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataValue14 {
    pub msb: u8,
    pub lsb: u8,
    pub has_lsb: bool,
}

impl DataValue14 {
    pub fn from_combined(combined: u16) -> Result<Self, NrpnPairError> {
        let (msb, lsb) = split_14bit(combined)?;
        Ok(Self {
            msb,
            lsb,
            has_lsb: true,
        })
    }

    pub fn combined(self) -> u16 {
        (u16::from(self.msb) << 7) | u16::from(self.lsb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedParamMessage {
    pub channel: u8,
    pub address: ParamAddress14,
    pub data: DataValue14,
    pub start_tick: u64,
    pub commit_tick: u64,
    pub start_seq: usize,
    pub commit_seq: usize,
    pub incremental_delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NullResetRecord {
    pub channel: u8,
    pub kind: ParameterKind,
    pub tick: u64,
    pub sequence_index: usize,
    pub previous_address: Option<ParamAddress14>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelAuditSummary {
    pub channel: u8,
    pub decoded_count: usize,
    pub null_reset_count: usize,
    pub unique_nrpn_addresses: usize,
    pub unique_rpn_addresses: usize,
    pub ended_cleanly_with_null: bool,
    pub last_active_address: Option<ParamAddress14>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NrpnValidationReport {
    pub messages: Vec<DecodedParamMessage>,
    pub null_resets: Vec<NullResetRecord>,
    pub ignored_cc_count: usize,
    pub channel_summaries: BTreeMap<u8, ChannelAuditSummary>,
    pub seen_channels: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NrpnPairError {
    InvalidConfig {
        reason: String,
    },
    TooManyEvents {
        actual: usize,
        limit: usize,
    },
    NonMonotonicTick {
        sequence_index: usize,
        previous_tick: u64,
        current_tick: u64,
    },
    ChannelOutOfRange {
        sequence_index: usize,
        channel: u8,
    },
    ControllerOutOfRange {
        sequence_index: usize,
        controller: u8,
    },
    DataByteOutOfRange {
        sequence_index: usize,
        controller: u8,
        value: u8,
    },
    Value14OutOfRange {
        value: u16,
    },
    PairGapExceeded {
        channel: u8,
        sequence_index: usize,
        gap_ticks: u64,
        limit_ticks: u64,
    },
    MissingAddressMsb {
        channel: u8,
        kind: ParameterKind,
        sequence_index: usize,
    },
    MissingAddressLsb {
        channel: u8,
        kind: ParameterKind,
        sequence_index: usize,
    },
    MismatchedAddressKind {
        channel: u8,
        expected: ParameterKind,
        actual: ParameterKind,
        sequence_index: usize,
    },
    RunningSwitchWithoutNull {
        channel: u8,
        previous: ParamAddress14,
        next_kind: ParameterKind,
        sequence_index: usize,
    },
    DataWithoutActiveAddress {
        channel: u8,
        controller: u8,
        sequence_index: usize,
    },
    DataLsbWithoutMsb {
        channel: u8,
        sequence_index: usize,
    },
    MissingDataLsb {
        channel: u8,
        address: ParamAddress14,
        sequence_index: usize,
    },
    IncrementalDisabled {
        channel: u8,
        controller: u8,
        sequence_index: usize,
    },
    IncrementalOverflow {
        channel: u8,
        address: ParamAddress14,
        current: u16,
        delta: i32,
        sequence_index: usize,
    },
    PartialNullReset {
        channel: u8,
        kind: ParameterKind,
        sequence_index: usize,
    },
    MissingFinalNullReset {
        channel: u8,
        address: ParamAddress14,
    },
    PendingAddressIncomplete {
        channel: u8,
        kind: ParameterKind,
        sequence_index: usize,
    },
    PendingDataIncomplete {
        channel: u8,
        address: ParamAddress14,
        sequence_index: usize,
    },
}

impl NrpnPairError {
    pub fn message_zh(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for NrpnPairError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "NRPN 校验配置无效：{}", reason),
            Self::TooManyEvents { actual, limit } => {
                write!(f, "CC 事件数量超出上限：实际 {}，上限 {}", actual, limit)
            }
            Self::NonMonotonicTick {
                sequence_index,
                previous_tick,
                current_tick,
            } => write!(
                f,
                "事件序号 {} 的时间刻未保持单调递增：前序 {}，当前 {}",
                sequence_index, previous_tick, current_tick
            ),
            Self::ChannelOutOfRange {
                sequence_index,
                channel,
            } => write!(
                f,
                "事件序号 {} 的 MIDI 通道越界：{}（合法范围 0..=15）",
                sequence_index, channel
            ),
            Self::ControllerOutOfRange {
                sequence_index,
                controller,
            } => write!(
                f,
                "事件序号 {} 的控制器编号越界：{}（合法范围 0..=127）",
                sequence_index, controller
            ),
            Self::DataByteOutOfRange {
                sequence_index,
                controller,
                value,
            } => write!(
                f,
                "事件序号 {} 的控制器 CC{} 数据字节越界：{}（合法范围 0..=127）",
                sequence_index, controller, value
            ),
            Self::Value14OutOfRange { value } => {
                write!(f, "14 位参数数值越界：{}（合法范围 0..=16383）", value)
            }
            Self::PairGapExceeded {
                channel,
                sequence_index,
                gap_ticks,
                limit_ticks,
            } => write!(
                f,
                "通道 {} 事件序号 {} 的 MSB/LSB 配对间隔超限：实际 {} tick，上限 {} tick",
                channel, sequence_index, gap_ticks, limit_ticks
            ),
            Self::MissingAddressMsb {
                channel,
                kind,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 在 {} 缺少参数编号 MSB",
                channel,
                sequence_index,
                kind.label_zh()
            ),
            Self::MissingAddressLsb {
                channel,
                kind,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 在 {} 缺少参数编号 LSB",
                channel,
                sequence_index,
                kind.label_zh()
            ),
            Self::MismatchedAddressKind {
                channel,
                expected,
                actual,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 的参数类型冲突：期待 {}，实际收到 {}",
                channel,
                sequence_index,
                expected.label_zh(),
                actual.label_zh()
            ),
            Self::RunningSwitchWithoutNull {
                channel,
                previous,
                next_kind,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 在未执行空值复位的情况下从 {} ({},{}) 切换至 {}",
                channel,
                sequence_index,
                previous.kind.label_zh(),
                previous.msb,
                previous.lsb,
                next_kind.label_zh()
            ),
            Self::DataWithoutActiveAddress {
                channel,
                controller,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 收到数据控制器 CC{}，但当前无活跃参数地址",
                channel, sequence_index, controller
            ),
            Self::DataLsbWithoutMsb {
                channel,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 在未收到数据 MSB 时出现数据 LSB",
                channel, sequence_index
            ),
            Self::MissingDataLsb {
                channel,
                address,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 的 {} ({},{}) 缺少必需的数据 LSB",
                channel,
                sequence_index,
                address.kind.label_zh(),
                address.msb,
                address.lsb
            ),
            Self::IncrementalDisabled {
                channel,
                controller,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 收到增减控制器 CC{}，但当前策略未启用步进增减",
                channel, sequence_index, controller
            ),
            Self::IncrementalOverflow {
                channel,
                address,
                current,
                delta,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 对 {} ({},{}) 执行步进 {} 导致 14 位溢出（当前值 {}）",
                channel,
                sequence_index,
                address.kind.label_zh(),
                address.msb,
                address.lsb,
                delta,
                current
            ),
            Self::PartialNullReset {
                channel,
                kind,
                sequence_index,
            } => write!(
                f,
                "通道 {} 事件序号 {} 出现不完整的 {} 空值复位（仅单字节为 127）",
                channel,
                sequence_index,
                kind.label_zh()
            ),
            Self::MissingFinalNullReset { channel, address } => write!(
                f,
                "通道 {} 在流结束时仍保留活跃参数 {} ({},{})，缺少 RPN/NRPN 空值复位",
                channel,
                address.kind.label_zh(),
                address.msb,
                address.lsb
            ),
            Self::PendingAddressIncomplete {
                channel,
                kind,
                sequence_index,
            } => write!(
                f,
                "通道 {} 在流结束时仍有未配对完成的 {} 参数地址（起始事件序号 {}）",
                channel,
                kind.label_zh(),
                sequence_index
            ),
            Self::PendingDataIncomplete {
                channel,
                address,
                sequence_index,
            } => write!(
                f,
                "通道 {} 在流结束时仍有未提交完成的 {} ({},{}) 数据 MSB（起始事件序号 {}）",
                channel,
                address.kind.label_zh(),
                address.msb,
                address.lsb,
                sequence_index
            ),
        }
    }
}

impl std::error::Error for NrpnPairError {}

#[derive(Debug, Clone, Copy)]
struct PendingAddress {
    kind: ParameterKind,
    msb: Option<u8>,
    lsb: Option<u8>,
    start_tick: u64,
    start_seq: usize,
}

#[derive(Debug, Clone, Copy)]
struct PendingData {
    msb: u8,
    start_tick: u64,
    start_seq: usize,
}

#[derive(Debug, Clone)]
struct ChannelState {
    pending_address: Option<PendingAddress>,
    active_address: Option<ParamAddress14>,
    pending_data: Option<PendingData>,
    last_data: Option<DataValue14>,
    decoded_count: usize,
    null_reset_count: usize,
    nrpn_addresses: BTreeSet<u16>,
    rpn_addresses: BTreeSet<u16>,
    ended_cleanly_with_null: bool,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            pending_address: None,
            active_address: None,
            pending_data: None,
            last_data: None,
            decoded_count: 0,
            null_reset_count: 0,
            nrpn_addresses: BTreeSet::new(),
            rpn_addresses: BTreeSet::new(),
            ended_cleanly_with_null: true,
        }
    }
}

pub fn default_nrpn_spec_config() -> NrpnSpecConfig {
    NrpnSpecConfig {
        policy: PairingPolicyKind::StrictMsbThenLsb,
        require_null_reset_at_end: true,
        require_data_lsb: true,
        allow_incremental_step: true,
        max_pair_gap_ticks: DEFAULT_MAX_PAIR_GAP_TICKS,
        max_events: DEFAULT_MAX_EVENTS,
        reject_running_switch_without_null: false,
    }
}

pub fn validate_nrpn_config(config: &NrpnSpecConfig) -> Result<(), NrpnPairError> {
    if config.max_events == 0 {
        return Err(NrpnPairError::InvalidConfig {
            reason: String::from("最大事件数不能为 0"),
        });
    }
    if config.max_pair_gap_ticks == 0 {
        return Err(NrpnPairError::InvalidConfig {
            reason: String::from("MSB/LSB 最大配对时间间隔不能为 0"),
        });
    }
    Ok(())
}

pub fn combine_14bit(msb: u8, lsb: u8) -> Result<u16, NrpnPairError> {
    if msb > MAX_DATA_BYTE {
        return Err(NrpnPairError::DataByteOutOfRange {
            sequence_index: 0,
            controller: CC_DATA_ENTRY_MSB,
            value: msb,
        });
    }
    if lsb > MAX_DATA_BYTE {
        return Err(NrpnPairError::DataByteOutOfRange {
            sequence_index: 0,
            controller: CC_DATA_ENTRY_LSB,
            value: lsb,
        });
    }
    Ok((u16::from(msb) << 7) | u16::from(lsb))
}

pub fn split_14bit(value: u16) -> Result<(u8, u8), NrpnPairError> {
    if value > MAX_14BIT_VALUE {
        return Err(NrpnPairError::Value14OutOfRange { value });
    }
    let msb = (value >> 7) as u8;
    let lsb = (value & 0x7F) as u8;
    Ok((msb, lsb))
}

pub fn encode_rpn_null_reset(
    channel: u8,
    tick: u64,
    start_seq: usize,
) -> Result<Vec<CcEvent>, NrpnPairError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(NrpnPairError::ChannelOutOfRange {
            sequence_index: start_seq,
            channel,
        });
    }
    Ok(vec![
        CcEvent {
            sequence_index: start_seq,
            tick,
            channel,
            controller: CC_RPN_MSB,
            value: NULL_DATA_BYTE,
        },
        CcEvent {
            sequence_index: start_seq.saturating_add(1),
            tick,
            channel,
            controller: CC_RPN_LSB,
            value: NULL_DATA_BYTE,
        },
    ])
}

pub fn encode_param_write_sequence(
    channel: u8,
    address: ParamAddress14,
    value_14bit: u16,
    start_tick: u64,
    step_ticks: u64,
    append_null_reset: bool,
    start_seq: usize,
) -> Result<Vec<CcEvent>, NrpnPairError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(NrpnPairError::ChannelOutOfRange {
            sequence_index: start_seq,
            channel,
        });
    }
    if address.msb > MAX_DATA_BYTE || address.lsb > MAX_DATA_BYTE {
        return Err(NrpnPairError::DataByteOutOfRange {
            sequence_index: start_seq,
            controller: match address.kind {
                ParameterKind::Rpn => CC_RPN_MSB,
                ParameterKind::Nrpn => CC_NRPN_MSB,
            },
            value: address.msb.max(address.lsb),
        });
    }
    let (data_msb, data_lsb) = split_14bit(value_14bit)?;
    let (cc_msb, cc_lsb) = match address.kind {
        ParameterKind::Rpn => (CC_RPN_MSB, CC_RPN_LSB),
        ParameterKind::Nrpn => (CC_NRPN_MSB, CC_NRPN_LSB),
    };
    let mut seq = start_seq;
    let mut tick = start_tick;
    let mut out = Vec::with_capacity(if append_null_reset { 6 } else { 4 });

    out.push(CcEvent {
        sequence_index: seq,
        tick,
        channel,
        controller: cc_msb,
        value: address.msb,
    });
    seq = seq.saturating_add(1);
    tick = tick.saturating_add(step_ticks);

    out.push(CcEvent {
        sequence_index: seq,
        tick,
        channel,
        controller: cc_lsb,
        value: address.lsb,
    });
    seq = seq.saturating_add(1);
    tick = tick.saturating_add(step_ticks);

    out.push(CcEvent {
        sequence_index: seq,
        tick,
        channel,
        controller: CC_DATA_ENTRY_MSB,
        value: data_msb,
    });
    seq = seq.saturating_add(1);
    tick = tick.saturating_add(step_ticks);

    out.push(CcEvent {
        sequence_index: seq,
        tick,
        channel,
        controller: CC_DATA_ENTRY_LSB,
        value: data_lsb,
    });
    seq = seq.saturating_add(1);
    tick = tick.saturating_add(step_ticks);

    if append_null_reset {
        let mut reset_events = encode_rpn_null_reset(channel, tick, seq)?;
        out.append(&mut reset_events);
    }

    Ok(out)
}

fn check_gap(
    channel: u8,
    start_tick: u64,
    current_tick: u64,
    sequence_index: usize,
    limit_ticks: u64,
) -> Result<(), NrpnPairError> {
    let gap_ticks = current_tick.saturating_sub(start_tick);
    if gap_ticks > limit_ticks {
        return Err(NrpnPairError::PairGapExceeded {
            channel,
            sequence_index,
            gap_ticks,
            limit_ticks,
        });
    }
    Ok(())
}

fn flush_pending_data_msb_only(
    channel: u8,
    state: &mut ChannelState,
    config: &NrpnSpecConfig,
    messages: &mut Vec<DecodedParamMessage>,
    next_seq: usize,
) -> Result<(), NrpnPairError> {
    if let Some(pending) = state.pending_data.take() {
        let Some(address) = state.active_address else {
            return Err(NrpnPairError::DataWithoutActiveAddress {
                channel,
                controller: CC_DATA_ENTRY_MSB,
                sequence_index: pending.start_seq,
            });
        };
        if config.require_data_lsb {
            return Err(NrpnPairError::MissingDataLsb {
                channel,
                address,
                sequence_index: next_seq,
            });
        }
        let data = DataValue14 {
            msb: pending.msb,
            lsb: 0,
            has_lsb: false,
        };
        record_decoded_message(
            channel,
            state,
            address,
            data,
            pending.start_tick,
            pending.start_tick,
            pending.start_seq,
            pending.start_seq,
            0,
            messages,
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn record_decoded_message(
    channel: u8,
    state: &mut ChannelState,
    address: ParamAddress14,
    data: DataValue14,
    start_tick: u64,
    commit_tick: u64,
    start_seq: usize,
    commit_seq: usize,
    incremental_delta: i32,
    messages: &mut Vec<DecodedParamMessage>,
) {
    state.last_data = Some(data);
    state.decoded_count = state.decoded_count.saturating_add(1);
    match address.kind {
        ParameterKind::Rpn => {
            state.rpn_addresses.insert(address.combined());
        }
        ParameterKind::Nrpn => {
            state.nrpn_addresses.insert(address.combined());
        }
    }
    messages.push(DecodedParamMessage {
        channel,
        address,
        data,
        start_tick,
        commit_tick,
        start_seq,
        commit_seq,
        incremental_delta,
    });
}

fn finalize_address_pair(
    channel: u8,
    state: &mut ChannelState,
    kind: ParameterKind,
    msb: u8,
    lsb: u8,
    event: CcEvent,
    null_resets: &mut Vec<NullResetRecord>,
) -> Result<(), NrpnPairError> {
    let address = ParamAddress14 { kind, msb, lsb };
    if address.is_null() {
        let previous = state.active_address.take();
        state.null_reset_count = state.null_reset_count.saturating_add(1);
        state.ended_cleanly_with_null = true;
        null_resets.push(NullResetRecord {
            channel,
            kind,
            tick: event.tick,
            sequence_index: event.sequence_index,
            previous_address: previous,
        });
        return Ok(());
    }
    if msb == NULL_DATA_BYTE || lsb == NULL_DATA_BYTE {
        return Err(NrpnPairError::PartialNullReset {
            channel,
            kind,
            sequence_index: event.sequence_index,
        });
    }
    state.active_address = Some(address);
    state.last_data = None;
    state.ended_cleanly_with_null = false;
    Ok(())
}

fn handle_address_part(
    event: CcEvent,
    kind: ParameterKind,
    is_msb: bool,
    state: &mut ChannelState,
    config: &NrpnSpecConfig,
    messages: &mut Vec<DecodedParamMessage>,
    null_resets: &mut Vec<NullResetRecord>,
) -> Result<(), NrpnPairError> {
    flush_pending_data_msb_only(event.channel, state, config, messages, event.sequence_index)?;

    if config.reject_running_switch_without_null
        && state.pending_address.is_none()
        && let Some(active) = state.active_address
        && event.value != NULL_DATA_BYTE
    {
        return Err(NrpnPairError::RunningSwitchWithoutNull {
            channel: event.channel,
            previous: active,
            next_kind: kind,
            sequence_index: event.sequence_index,
        });
    }

    match state.pending_address.take() {
        None => {
            if is_msb {
                state.pending_address = Some(PendingAddress {
                    kind,
                    msb: Some(event.value),
                    lsb: None,
                    start_tick: event.tick,
                    start_seq: event.sequence_index,
                });
                Ok(())
            } else {
                match config.policy {
                    PairingPolicyKind::StrictMsbThenLsb => Err(NrpnPairError::MissingAddressMsb {
                        channel: event.channel,
                        kind,
                        sequence_index: event.sequence_index,
                    }),
                    PairingPolicyKind::AllowLsbOnlyAfterMsb => {
                        if let Some(active) = state.active_address
                            && active.kind == kind
                        {
                            finalize_address_pair(
                                event.channel,
                                state,
                                kind,
                                active.msb,
                                event.value,
                                event,
                                null_resets,
                            )
                        } else {
                            Err(NrpnPairError::MissingAddressMsb {
                                channel: event.channel,
                                kind,
                                sequence_index: event.sequence_index,
                            })
                        }
                    }
                    PairingPolicyKind::AllowReversedPairWithinWindow => {
                        state.pending_address = Some(PendingAddress {
                            kind,
                            msb: None,
                            lsb: Some(event.value),
                            start_tick: event.tick,
                            start_seq: event.sequence_index,
                        });
                        Ok(())
                    }
                }
            }
        }
        Some(pending) => {
            if pending.kind != kind {
                return Err(NrpnPairError::MismatchedAddressKind {
                    channel: event.channel,
                    expected: pending.kind,
                    actual: kind,
                    sequence_index: event.sequence_index,
                });
            }
            check_gap(
                event.channel,
                pending.start_tick,
                event.tick,
                event.sequence_index,
                config.max_pair_gap_ticks,
            )?;
            if is_msb {
                if let Some(lsb) = pending.lsb {
                    finalize_address_pair(
                        event.channel,
                        state,
                        kind,
                        event.value,
                        lsb,
                        event,
                        null_resets,
                    )
                } else {
                    Err(NrpnPairError::MissingAddressLsb {
                        channel: event.channel,
                        kind,
                        sequence_index: event.sequence_index,
                    })
                }
            } else if let Some(msb) = pending.msb {
                finalize_address_pair(
                    event.channel,
                    state,
                    kind,
                    msb,
                    event.value,
                    event,
                    null_resets,
                )
            } else {
                Err(NrpnPairError::MissingAddressMsb {
                    channel: event.channel,
                    kind,
                    sequence_index: event.sequence_index,
                })
            }
        }
    }
}

pub fn validate_and_decode_cc_stream(
    events: &[CcEvent],
    config: &NrpnSpecConfig,
) -> Result<NrpnValidationReport, NrpnPairError> {
    validate_nrpn_config(config)?;
    if events.len() > config.max_events {
        return Err(NrpnPairError::TooManyEvents {
            actual: events.len(),
            limit: config.max_events,
        });
    }

    let mut channels: BTreeMap<u8, ChannelState> = BTreeMap::new();
    let mut seen_channels: BTreeSet<u8> = BTreeSet::new();
    let mut messages: Vec<DecodedParamMessage> = Vec::new();
    let mut null_resets: Vec<NullResetRecord> = Vec::new();
    let mut ignored_cc_count: usize = 0;
    let mut last_tick: Option<u64> = None;

    for &event in events {
        if let Some(prev) = last_tick
            && event.tick < prev
        {
            return Err(NrpnPairError::NonMonotonicTick {
                sequence_index: event.sequence_index,
                previous_tick: prev,
                current_tick: event.tick,
            });
        }
        last_tick = Some(event.tick);

        if event.channel > MAX_MIDI_CHANNEL {
            return Err(NrpnPairError::ChannelOutOfRange {
                sequence_index: event.sequence_index,
                channel: event.channel,
            });
        }
        if event.controller > MAX_DATA_BYTE {
            return Err(NrpnPairError::ControllerOutOfRange {
                sequence_index: event.sequence_index,
                controller: event.controller,
            });
        }
        if event.value > MAX_DATA_BYTE {
            return Err(NrpnPairError::DataByteOutOfRange {
                sequence_index: event.sequence_index,
                controller: event.controller,
                value: event.value,
            });
        }

        seen_channels.insert(event.channel);
        let state = channels
            .entry(event.channel)
            .or_insert_with(ChannelState::new);

        match event.controller {
            CC_NRPN_MSB => handle_address_part(
                event,
                ParameterKind::Nrpn,
                true,
                state,
                config,
                &mut messages,
                &mut null_resets,
            )?,
            CC_NRPN_LSB => handle_address_part(
                event,
                ParameterKind::Nrpn,
                false,
                state,
                config,
                &mut messages,
                &mut null_resets,
            )?,
            CC_RPN_MSB => handle_address_part(
                event,
                ParameterKind::Rpn,
                true,
                state,
                config,
                &mut messages,
                &mut null_resets,
            )?,
            CC_RPN_LSB => handle_address_part(
                event,
                ParameterKind::Rpn,
                false,
                state,
                config,
                &mut messages,
                &mut null_resets,
            )?,
            CC_DATA_ENTRY_MSB => {
                if let Some(pending_addr) = state.pending_address {
                    return Err(NrpnPairError::PendingAddressIncomplete {
                        channel: event.channel,
                        kind: pending_addr.kind,
                        sequence_index: pending_addr.start_seq,
                    });
                }
                if state.active_address.is_none() {
                    return Err(NrpnPairError::DataWithoutActiveAddress {
                        channel: event.channel,
                        controller: event.controller,
                        sequence_index: event.sequence_index,
                    });
                }
                flush_pending_data_msb_only(
                    event.channel,
                    state,
                    config,
                    &mut messages,
                    event.sequence_index,
                )?;
                state.pending_data = Some(PendingData {
                    msb: event.value,
                    start_tick: event.tick,
                    start_seq: event.sequence_index,
                });
            }
            CC_DATA_ENTRY_LSB => {
                if let Some(pending_addr) = state.pending_address {
                    return Err(NrpnPairError::PendingAddressIncomplete {
                        channel: event.channel,
                        kind: pending_addr.kind,
                        sequence_index: pending_addr.start_seq,
                    });
                }
                let Some(address) = state.active_address else {
                    return Err(NrpnPairError::DataWithoutActiveAddress {
                        channel: event.channel,
                        controller: event.controller,
                        sequence_index: event.sequence_index,
                    });
                };
                if let Some(pending) = state.pending_data.take() {
                    check_gap(
                        event.channel,
                        pending.start_tick,
                        event.tick,
                        event.sequence_index,
                        config.max_pair_gap_ticks,
                    )?;
                    let data = DataValue14 {
                        msb: pending.msb,
                        lsb: event.value,
                        has_lsb: true,
                    };
                    record_decoded_message(
                        event.channel,
                        state,
                        address,
                        data,
                        pending.start_tick,
                        event.tick,
                        pending.start_seq,
                        event.sequence_index,
                        0,
                        &mut messages,
                    );
                } else if config.policy == PairingPolicyKind::AllowLsbOnlyAfterMsb
                    && let Some(previous_data) = state.last_data
                {
                    let data = DataValue14 {
                        msb: previous_data.msb,
                        lsb: event.value,
                        has_lsb: true,
                    };
                    record_decoded_message(
                        event.channel,
                        state,
                        address,
                        data,
                        event.tick,
                        event.tick,
                        event.sequence_index,
                        event.sequence_index,
                        0,
                        &mut messages,
                    );
                } else {
                    return Err(NrpnPairError::DataLsbWithoutMsb {
                        channel: event.channel,
                        sequence_index: event.sequence_index,
                    });
                }
            }
            CC_DATA_INC | CC_DATA_DEC => {
                if !config.allow_incremental_step {
                    return Err(NrpnPairError::IncrementalDisabled {
                        channel: event.channel,
                        controller: event.controller,
                        sequence_index: event.sequence_index,
                    });
                }
                if let Some(pending_addr) = state.pending_address {
                    return Err(NrpnPairError::PendingAddressIncomplete {
                        channel: event.channel,
                        kind: pending_addr.kind,
                        sequence_index: pending_addr.start_seq,
                    });
                }
                flush_pending_data_msb_only(
                    event.channel,
                    state,
                    config,
                    &mut messages,
                    event.sequence_index,
                )?;
                let Some(address) = state.active_address else {
                    return Err(NrpnPairError::DataWithoutActiveAddress {
                        channel: event.channel,
                        controller: event.controller,
                        sequence_index: event.sequence_index,
                    });
                };
                let step = if event.value == 0 {
                    1_i32
                } else {
                    i32::from(event.value)
                };
                let delta = if event.controller == CC_DATA_INC {
                    step
                } else {
                    -step
                };
                let current = state.last_data.map_or(0_u16, DataValue14::combined);
                let next_signed = i32::from(current).saturating_add(delta);
                if !(0..=i32::from(MAX_14BIT_VALUE)).contains(&next_signed) {
                    return Err(NrpnPairError::IncrementalOverflow {
                        channel: event.channel,
                        address,
                        current,
                        delta,
                        sequence_index: event.sequence_index,
                    });
                }
                let next_u16 = next_signed as u16;
                let data = DataValue14::from_combined(next_u16)?;
                record_decoded_message(
                    event.channel,
                    state,
                    address,
                    data,
                    event.tick,
                    event.tick,
                    event.sequence_index,
                    event.sequence_index,
                    delta,
                    &mut messages,
                );
            }
            _ => {
                ignored_cc_count = ignored_cc_count.saturating_add(1);
            }
        }
    }

    let mut channel_summaries: BTreeMap<u8, ChannelAuditSummary> = BTreeMap::new();
    for (&channel, state) in &mut channels {
        if let Some(pending_addr) = state.pending_address {
            return Err(NrpnPairError::PendingAddressIncomplete {
                channel,
                kind: pending_addr.kind,
                sequence_index: pending_addr.start_seq,
            });
        }
        if let Some(pending_data) = state.pending_data {
            if let Some(address) = state.active_address {
                if config.require_data_lsb {
                    return Err(NrpnPairError::PendingDataIncomplete {
                        channel,
                        address,
                        sequence_index: pending_data.start_seq,
                    });
                }
                let data = DataValue14 {
                    msb: pending_data.msb,
                    lsb: 0,
                    has_lsb: false,
                };
                record_decoded_message(
                    channel,
                    state,
                    address,
                    data,
                    pending_data.start_tick,
                    pending_data.start_tick,
                    pending_data.start_seq,
                    pending_data.start_seq,
                    0,
                    &mut messages,
                );
            } else {
                return Err(NrpnPairError::DataWithoutActiveAddress {
                    channel,
                    controller: CC_DATA_ENTRY_MSB,
                    sequence_index: pending_data.start_seq,
                });
            }
        }
        if config.require_null_reset_at_end
            && let Some(active) = state.active_address
        {
            return Err(NrpnPairError::MissingFinalNullReset {
                channel,
                address: active,
            });
        }
        channel_summaries.insert(
            channel,
            ChannelAuditSummary {
                channel,
                decoded_count: state.decoded_count,
                null_reset_count: state.null_reset_count,
                unique_nrpn_addresses: state.nrpn_addresses.len(),
                unique_rpn_addresses: state.rpn_addresses.len(),
                ended_cleanly_with_null: state.ended_cleanly_with_null,
                last_active_address: state.active_address,
            },
        );
    }

    Ok(NrpnValidationReport {
        messages,
        null_resets,
        ignored_cc_count,
        channel_summaries,
        seen_channels,
    })
}

#[cfg(test)]
mod tests;
