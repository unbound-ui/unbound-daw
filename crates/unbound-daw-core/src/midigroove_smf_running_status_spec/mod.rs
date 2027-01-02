use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DATA_BYTE_MAX: u8 = 0x7F;
const VLQ_CONT_BIT: u8 = 0x80;
const VLQ_DATA_MASK: u8 = 0x7F;
const VLQ_MAX_BYTES: usize = 4;
const VLQ_MAX_VALUE: u64 = 0x0FFF_FFFF;
const DEFAULT_MAX_EVENTS: usize = 65_536;
const DEFAULT_MAX_PAYLOAD_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelMessageKind {
    NoteOff,
    NoteOn,
    PolyAftertouch,
    ControlChange,
    ProgramChange,
    ChannelAftertouch,
    PitchBend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMessage {
    pub status: u8,
    pub channel: u8,
    pub kind: ChannelMessageKind,
    pub data1: u8,
    pub data2: Option<u8>,
    pub used_running_status: bool,
    pub is_implicit_note_off: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResetReason {
    SysexStart,
    SysexEscape,
    MetaEvent,
    SystemCommon,
    ErrorRecovery,
    ExplicitReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedEventKind {
    Channel(ChannelMessage),
    Sysex { introducer: u8, payload: Vec<u8> },
    Meta { meta_type: u8, payload: Vec<u8> },
    RealTimeIgnored { status: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedSmfEvent {
    pub index: usize,
    pub offset: usize,
    pub delta_ticks: u64,
    pub absolute_ticks: u64,
    pub kind: DecodedEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DecodeErrorCode {
    PrematureEof,
    InvalidVlqOverflow,
    OrphanDataByte,
    TruncatedChannelData,
    DisallowedSystemCommon,
    DisallowedRealTime,
    InvalidSysexLength,
    InvalidMetaLength,
    MaxEventsExceeded,
    InvalidEventSequence,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeError {
    pub code: DecodeErrorCode,
    pub offset: usize,
    pub byte: Option<u8>,
    pub message: String,
}

impl DecodeError {
    pub fn new(code: DecodeErrorCode, offset: usize, byte: Option<u8>, message: String) -> Self {
        Self {
            code,
            offset,
            byte,
            message,
        }
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "偏移 {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for DecodeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningStatusDiagnostic {
    pub offset: usize,
    pub code: DecodeErrorCode,
    pub skipped_bytes: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryPolicy {
    Strict,
    ResyncOnNextStatus,
    IgnoreRealTimeKeepStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeConfig {
    pub policy: RecoveryPolicy,
    pub max_events: usize,
    pub max_payload_bytes: usize,
}

impl Default for DecodeConfig {
    fn default() -> Self {
        Self {
            policy: RecoveryPolicy::Strict,
            max_events: DEFAULT_MAX_EVENTS,
            max_payload_bytes: DEFAULT_MAX_PAYLOAD_BYTES,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningStatusStats {
    pub total_events: usize,
    pub channel_events: usize,
    pub running_status_hits: usize,
    pub implicit_note_offs: usize,
    pub sysex_events: usize,
    pub meta_events: usize,
    pub realtime_ignored: usize,
    pub reset_counts: BTreeMap<ResetReason, usize>,
    pub channel_counts: BTreeMap<u8, usize>,
    pub channels_seen: BTreeSet<u8>,
    pub error_count: usize,
    pub recovered_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningStatusState {
    pub active_status: Option<u8>,
    pub absolute_ticks: u64,
    pub last_reset: Option<ResetReason>,
    pub stats: RunningStatusStats,
}

impl RunningStatusState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_channel_status(&mut self, status: u8) {
        if is_channel_status(status) {
            self.active_status = Some(status);
        }
    }

    pub fn reset(&mut self, reason: ResetReason) {
        if self.active_status.is_some() {
            let entry = self.stats.reset_counts.entry(reason).or_insert(0);
            *entry = entry.saturating_add(1);
        }
        self.active_status = None;
        self.last_reset = Some(reason);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeReport {
    pub events: Vec<DecodedSmfEvent>,
    pub diagnostics: Vec<RunningStatusDiagnostic>,
    pub stats: RunningStatusStats,
    pub final_running_status: Option<u8>,
    pub consumed_bytes: usize,
}

pub fn default_max_events() -> usize {
    DEFAULT_MAX_EVENTS
}

pub fn default_max_payload_bytes() -> usize {
    DEFAULT_MAX_PAYLOAD_BYTES
}

pub fn is_data_byte(byte: u8) -> bool {
    byte <= DATA_BYTE_MAX
}

pub fn is_channel_status(byte: u8) -> bool {
    (0x80..=0xEF).contains(&byte)
}

pub fn is_sysex_byte(byte: u8) -> bool {
    byte == 0xF0 || byte == 0xF7
}

pub fn is_meta_byte(byte: u8) -> bool {
    byte == 0xFF
}

pub fn is_system_common(byte: u8) -> bool {
    (0xF1..=0xF6).contains(&byte)
}

pub fn is_system_realtime(byte: u8) -> bool {
    (0xF8..=0xFE).contains(&byte)
}

pub fn classify_channel_status(status: u8) -> Option<ChannelMessageKind> {
    match status & 0xF0 {
        0x80 => Some(ChannelMessageKind::NoteOff),
        0x90 => Some(ChannelMessageKind::NoteOn),
        0xA0 => Some(ChannelMessageKind::PolyAftertouch),
        0xB0 => Some(ChannelMessageKind::ControlChange),
        0xC0 => Some(ChannelMessageKind::ProgramChange),
        0xD0 => Some(ChannelMessageKind::ChannelAftertouch),
        0xE0 => Some(ChannelMessageKind::PitchBend),
        _ => None,
    }
}

pub fn channel_data_len(status: u8) -> Option<usize> {
    match classify_channel_status(status)? {
        ChannelMessageKind::ProgramChange | ChannelMessageKind::ChannelAftertouch => Some(1),
        ChannelMessageKind::NoteOff
        | ChannelMessageKind::NoteOn
        | ChannelMessageKind::PolyAftertouch
        | ChannelMessageKind::ControlChange
        | ChannelMessageKind::PitchBend => Some(2),
    }
}

pub fn decode_vlq(input: &[u8], offset: usize) -> Result<(u64, usize), DecodeError> {
    let mut value: u64 = 0;
    let mut pos = offset;
    for step in 0..VLQ_MAX_BYTES {
        let byte = match input.get(pos).copied() {
            Some(b) => b,
            None => {
                return Err(DecodeError::new(
                    DecodeErrorCode::PrematureEof,
                    pos,
                    None,
                    "读取变长整数时意外遇到轨道数据末尾".to_string(),
                ));
            }
        };
        pos = pos.saturating_add(1);
        value = (value << 7) | u64::from(byte & VLQ_DATA_MASK);
        if value > VLQ_MAX_VALUE {
            return Err(DecodeError::new(
                DecodeErrorCode::InvalidVlqOverflow,
                offset,
                Some(byte),
                "变长整数超出标准 MIDI 四字节上限".to_string(),
            ));
        }
        if (byte & VLQ_CONT_BIT) == 0 {
            return Ok((value, pos));
        }
        if step + 1 == VLQ_MAX_BYTES {
            return Err(DecodeError::new(
                DecodeErrorCode::InvalidVlqOverflow,
                offset,
                Some(byte),
                "变长整数连续超过四个字节".to_string(),
            ));
        }
    }
    Err(DecodeError::new(
        DecodeErrorCode::InvalidVlqOverflow,
        offset,
        None,
        "变长整数格式非法".to_string(),
    ))
}

fn find_next_resync_status(input: &[u8], start: usize) -> usize {
    let mut pos = start;
    while let Some(&b) = input.get(pos) {
        if !is_data_byte(b) {
            return pos;
        }
        pos = pos.saturating_add(1);
    }
    input.len()
}

fn record_diagnostic(
    diagnostics: &mut Vec<RunningStatusDiagnostic>,
    state: &mut RunningStatusState,
    offset: usize,
    code: DecodeErrorCode,
    skipped_bytes: usize,
    message: String,
) {
    state.stats.error_count = state.stats.error_count.saturating_add(1);
    state.stats.recovered_count = state.stats.recovered_count.saturating_add(1);
    diagnostics.push(RunningStatusDiagnostic {
        offset,
        code,
        skipped_bytes,
        message,
    });
}

fn decode_channel_payload(
    input: &[u8],
    offset: usize,
    status: u8,
    used_running_status: bool,
) -> Result<(ChannelMessage, usize), DecodeError> {
    let kind = match classify_channel_status(status) {
        Some(k) => k,
        None => {
            return Err(DecodeError::new(
                DecodeErrorCode::OrphanDataByte,
                offset,
                Some(status),
                "非法通道状态字节".to_string(),
            ));
        }
    };
    let required_len = match channel_data_len(status) {
        Some(n) => n,
        None => {
            return Err(DecodeError::new(
                DecodeErrorCode::OrphanDataByte,
                offset,
                Some(status),
                "无法确定通道消息数据长度".to_string(),
            ));
        }
    };
    let data1 = match input.get(offset).copied() {
        Some(b) if is_data_byte(b) => b,
        Some(b) => {
            return Err(DecodeError::new(
                DecodeErrorCode::TruncatedChannelData,
                offset,
                Some(b),
                format!("通道消息首数据字节非法，收到 0x{b:02X}"),
            ));
        }
        None => {
            return Err(DecodeError::new(
                DecodeErrorCode::PrematureEof,
                offset,
                None,
                "通道消息缺少首数据字节".to_string(),
            ));
        }
    };
    let mut next_pos = offset.saturating_add(1);
    let data2 = if required_len == 2 {
        match input.get(next_pos).copied() {
            Some(b) if is_data_byte(b) => {
                next_pos = next_pos.saturating_add(1);
                Some(b)
            }
            Some(b) => {
                return Err(DecodeError::new(
                    DecodeErrorCode::TruncatedChannelData,
                    next_pos,
                    Some(b),
                    format!("通道消息次数据字节非法，收到 0x{b:02X}"),
                ));
            }
            None => {
                return Err(DecodeError::new(
                    DecodeErrorCode::PrematureEof,
                    next_pos,
                    None,
                    "通道消息缺少次数据字节".to_string(),
                ));
            }
        }
    } else {
        None
    };
    let is_implicit_note_off = kind == ChannelMessageKind::NoteOn && data2 == Some(0);
    let channel = status & 0x0F;
    Ok((
        ChannelMessage {
            status,
            channel,
            kind,
            data1,
            data2,
            used_running_status,
            is_implicit_note_off,
        },
        next_pos,
    ))
}

fn read_bounded_payload(
    input: &[u8],
    len_offset: usize,
    max_payload_bytes: usize,
    err_code: DecodeErrorCode,
    label: &str,
) -> Result<(Vec<u8>, usize), DecodeError> {
    let (raw_len, payload_start) = decode_vlq(input, len_offset)?;
    let payload_len = match usize::try_from(raw_len) {
        Ok(n) if n <= max_payload_bytes => n,
        _ => {
            return Err(DecodeError::new(
                err_code,
                len_offset,
                None,
                format!("{label}长度 {raw_len} 超过上限 {max_payload_bytes}"),
            ));
        }
    };
    let payload_end = match payload_start.checked_add(payload_len) {
        Some(end) if end <= input.len() => end,
        _ => {
            return Err(DecodeError::new(
                DecodeErrorCode::PrematureEof,
                payload_start,
                None,
                format!("{label}载荷被截断，期望 {payload_len} 字节"),
            ));
        }
    };
    Ok((input[payload_start..payload_end].to_vec(), payload_end))
}

pub fn decode_smf_track(input: &[u8], config: &DecodeConfig) -> Result<DecodeReport, DecodeError> {
    let mut state = RunningStatusState::new();
    let mut events = Vec::new();
    let mut diagnostics = Vec::new();
    let mut pos: usize = 0;
    let mut at_resynced_status = false;

    while pos < input.len() {
        if events.len() >= config.max_events {
            return Err(DecodeError::new(
                DecodeErrorCode::MaxEventsExceeded,
                pos,
                input.get(pos).copied(),
                format!("事件数量超过上限 {}", config.max_events),
            ));
        }

        let event_offset = pos;
        let (delta_ticks, status_pos) = if at_resynced_status {
            at_resynced_status = false;
            (0, pos)
        } else {
            match decode_vlq(input, pos) {
                Ok(pair) => pair,
                Err(err) => {
                    if config.policy == RecoveryPolicy::Strict {
                        return Err(err);
                    }
                    let next = find_next_resync_status(input, pos.saturating_add(1));
                    state.reset(ResetReason::ErrorRecovery);
                    record_diagnostic(
                        &mut diagnostics,
                        &mut state,
                        event_offset,
                        err.code,
                        next.saturating_sub(pos),
                        err.message,
                    );
                    at_resynced_status = next < input.len();
                    pos = next;
                    continue;
                }
            }
        };

        let first = match input.get(status_pos).copied() {
            Some(b) => b,
            None => {
                let err = DecodeError::new(
                    DecodeErrorCode::PrematureEof,
                    status_pos,
                    None,
                    "读取事件状态字节时意外遇到轨道末尾".to_string(),
                );
                if config.policy == RecoveryPolicy::Strict {
                    return Err(err);
                }
                record_diagnostic(
                    &mut diagnostics,
                    &mut state,
                    status_pos,
                    err.code,
                    0,
                    err.message,
                );
                pos = input.len();
                break;
            }
        };

        if is_system_realtime(first) {
            if config.policy == RecoveryPolicy::IgnoreRealTimeKeepStatus {
                state.stats.realtime_ignored = state.stats.realtime_ignored.saturating_add(1);
                let next_tick = state.absolute_ticks.saturating_add(delta_ticks);
                state.absolute_ticks = next_tick;
                events.push(DecodedSmfEvent {
                    index: events.len(),
                    offset: event_offset,
                    delta_ticks,
                    absolute_ticks: next_tick,
                    kind: DecodedEventKind::RealTimeIgnored { status: first },
                });
                state.stats.total_events = events.len();
                pos = status_pos.saturating_add(1);
                continue;
            }
            let err = DecodeError::new(
                DecodeErrorCode::DisallowedRealTime,
                status_pos,
                Some(first),
                format!("轨道流中出现非法实时字节 0x{first:02X}"),
            );
            if config.policy == RecoveryPolicy::Strict {
                return Err(err);
            }
            record_diagnostic(
                &mut diagnostics,
                &mut state,
                status_pos,
                err.code,
                1,
                err.message,
            );
            pos = status_pos.saturating_add(1);
            continue;
        }

        if is_meta_byte(first) {
            let meta_type = match input.get(status_pos.saturating_add(1)).copied() {
                Some(t) => t,
                None => {
                    let err = DecodeError::new(
                        DecodeErrorCode::PrematureEof,
                        status_pos.saturating_add(1),
                        None,
                        "元事件缺少类型字节".to_string(),
                    );
                    if config.policy == RecoveryPolicy::Strict {
                        return Err(err);
                    }
                    state.reset(ResetReason::ErrorRecovery);
                    record_diagnostic(
                        &mut diagnostics,
                        &mut state,
                        status_pos,
                        err.code,
                        input.len().saturating_sub(status_pos),
                        err.message,
                    );
                    pos = input.len();
                    break;
                }
            };
            match read_bounded_payload(
                input,
                status_pos.saturating_add(2),
                config.max_payload_bytes,
                DecodeErrorCode::InvalidMetaLength,
                "元事件",
            ) {
                Ok((payload, end_pos)) => {
                    state.reset(ResetReason::MetaEvent);
                    let next_tick = state.absolute_ticks.saturating_add(delta_ticks);
                    state.absolute_ticks = next_tick;
                    state.stats.meta_events = state.stats.meta_events.saturating_add(1);
                    events.push(DecodedSmfEvent {
                        index: events.len(),
                        offset: event_offset,
                        delta_ticks,
                        absolute_ticks: next_tick,
                        kind: DecodedEventKind::Meta { meta_type, payload },
                    });
                    state.stats.total_events = events.len();
                    pos = end_pos;
                }
                Err(err) => {
                    if config.policy == RecoveryPolicy::Strict {
                        return Err(err);
                    }
                    state.reset(ResetReason::ErrorRecovery);
                    let next = find_next_resync_status(input, status_pos.saturating_add(2));
                    record_diagnostic(
                        &mut diagnostics,
                        &mut state,
                        err.offset,
                        err.code,
                        next.saturating_sub(status_pos),
                        err.message,
                    );
                    at_resynced_status = next < input.len();
                    pos = next;
                }
            }
            continue;
        }

        if is_sysex_byte(first) {
            let reason = if first == 0xF0 {
                ResetReason::SysexStart
            } else {
                ResetReason::SysexEscape
            };
            match read_bounded_payload(
                input,
                status_pos.saturating_add(1),
                config.max_payload_bytes,
                DecodeErrorCode::InvalidSysexLength,
                "系统独占事件",
            ) {
                Ok((payload, end_pos)) => {
                    state.reset(reason);
                    let next_tick = state.absolute_ticks.saturating_add(delta_ticks);
                    state.absolute_ticks = next_tick;
                    state.stats.sysex_events = state.stats.sysex_events.saturating_add(1);
                    events.push(DecodedSmfEvent {
                        index: events.len(),
                        offset: event_offset,
                        delta_ticks,
                        absolute_ticks: next_tick,
                        kind: DecodedEventKind::Sysex {
                            introducer: first,
                            payload,
                        },
                    });
                    state.stats.total_events = events.len();
                    pos = end_pos;
                }
                Err(err) => {
                    if config.policy == RecoveryPolicy::Strict {
                        return Err(err);
                    }
                    state.reset(ResetReason::ErrorRecovery);
                    let next = find_next_resync_status(input, status_pos.saturating_add(1));
                    record_diagnostic(
                        &mut diagnostics,
                        &mut state,
                        err.offset,
                        err.code,
                        next.saturating_sub(status_pos),
                        err.message,
                    );
                    at_resynced_status = next < input.len();
                    pos = next;
                }
            }
            continue;
        }

        if is_system_common(first) {
            state.reset(ResetReason::SystemCommon);
            let err = DecodeError::new(
                DecodeErrorCode::DisallowedSystemCommon,
                status_pos,
                Some(first),
                format!("轨道流中出现非法系统公共字节 0x{first:02X}"),
            );
            if config.policy == RecoveryPolicy::Strict {
                return Err(err);
            }
            let next = find_next_resync_status(input, status_pos.saturating_add(1));
            record_diagnostic(
                &mut diagnostics,
                &mut state,
                status_pos,
                err.code,
                next.saturating_sub(status_pos),
                err.message,
            );
            at_resynced_status = next < input.len();
            pos = next;
            continue;
        }

        let (status, data_offset, used_running_status) = if is_channel_status(first) {
            (first, status_pos.saturating_add(1), false)
        } else {
            match state.active_status {
                Some(active) => (active, status_pos, true),
                None => {
                    let err = DecodeError::new(
                        DecodeErrorCode::OrphanDataByte,
                        status_pos,
                        Some(first),
                        format!("无有效运行状态时收到孤立数据字节 0x{first:02X}"),
                    );
                    if config.policy == RecoveryPolicy::Strict {
                        return Err(err);
                    }
                    let next = find_next_resync_status(input, status_pos.saturating_add(1));
                    state.reset(ResetReason::ErrorRecovery);
                    record_diagnostic(
                        &mut diagnostics,
                        &mut state,
                        status_pos,
                        err.code,
                        next.saturating_sub(status_pos),
                        err.message,
                    );
                    at_resynced_status = next < input.len();
                    pos = next;
                    continue;
                }
            }
        };

        match decode_channel_payload(input, data_offset, status, used_running_status) {
            Ok((msg, end_pos)) => {
                state.set_channel_status(status);
                let next_tick = state.absolute_ticks.saturating_add(delta_ticks);
                state.absolute_ticks = next_tick;
                state.stats.channel_events = state.stats.channel_events.saturating_add(1);
                if msg.used_running_status {
                    state.stats.running_status_hits =
                        state.stats.running_status_hits.saturating_add(1);
                }
                if msg.is_implicit_note_off {
                    state.stats.implicit_note_offs =
                        state.stats.implicit_note_offs.saturating_add(1);
                }
                let ch_entry = state.stats.channel_counts.entry(msg.channel).or_insert(0);
                *ch_entry = ch_entry.saturating_add(1);
                state.stats.channels_seen.insert(msg.channel);
                events.push(DecodedSmfEvent {
                    index: events.len(),
                    offset: event_offset,
                    delta_ticks,
                    absolute_ticks: next_tick,
                    kind: DecodedEventKind::Channel(msg),
                });
                state.stats.total_events = events.len();
                pos = end_pos;
            }
            Err(err) => {
                if config.policy == RecoveryPolicy::Strict {
                    return Err(err);
                }
                state.reset(ResetReason::ErrorRecovery);
                let next = find_next_resync_status(input, data_offset);
                record_diagnostic(
                    &mut diagnostics,
                    &mut state,
                    err.offset,
                    err.code,
                    next.saturating_sub(status_pos),
                    err.message,
                );
                at_resynced_status = next < input.len();
                pos = next;
            }
        }
    }

    Ok(DecodeReport {
        events,
        diagnostics,
        stats: state.stats,
        final_running_status: state.active_status,
        consumed_bytes: pos,
    })
}

pub fn validate_event_sequence(report: &DecodeReport) -> Result<(), DecodeError> {
    let mut prev_tick: u64 = 0;
    for (idx, event) in report.events.iter().enumerate() {
        if event.index != idx {
            return Err(DecodeError::new(
                DecodeErrorCode::InvalidEventSequence,
                event.offset,
                None,
                format!("事件序号不连续，期望 {idx}，实际 {}", event.index),
            ));
        }
        if event.absolute_ticks < prev_tick {
            return Err(DecodeError::new(
                DecodeErrorCode::InvalidEventSequence,
                event.offset,
                None,
                "事件绝对时戳出现倒退".to_string(),
            ));
        }
        prev_tick = event.absolute_ticks;
        if let DecodedEventKind::Channel(ref msg) = event.kind {
            if !is_channel_status(msg.status) || msg.channel > 15 {
                return Err(DecodeError::new(
                    DecodeErrorCode::InvalidEventSequence,
                    event.offset,
                    Some(msg.status),
                    "通道消息状态或通道号越界".to_string(),
                ));
            }
            if !is_data_byte(msg.data1) {
                return Err(DecodeError::new(
                    DecodeErrorCode::InvalidEventSequence,
                    event.offset,
                    Some(msg.data1),
                    "通道消息首数据字节超过 0x7F".to_string(),
                ));
            }
            if let Some(d2) = msg.data2
                && !is_data_byte(d2)
            {
                return Err(DecodeError::new(
                    DecodeErrorCode::InvalidEventSequence,
                    event.offset,
                    Some(d2),
                    "通道消息次数据字节超过 0x7F".to_string(),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
