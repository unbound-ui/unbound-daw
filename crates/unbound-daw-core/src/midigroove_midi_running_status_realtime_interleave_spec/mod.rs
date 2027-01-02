use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ByteKind {
    Data(u8),
    ChannelVoice(u8),
    SystemCommon(u8),
    SystemRealTime(u8),
}

impl ByteKind {
    pub fn classify(byte: u8) -> Self {
        if byte < 0x80 {
            Self::Data(byte)
        } else if byte < 0xF0 {
            Self::ChannelVoice(byte)
        } else if byte < 0xF8 {
            Self::SystemCommon(byte)
        } else {
            Self::SystemRealTime(byte)
        }
    }

    pub fn is_realtime(byte: u8) -> bool {
        byte >= 0xF8
    }

    pub fn is_undefined_realtime(byte: u8) -> bool {
        byte == 0xF9 || byte == 0xFD
    }

    pub fn is_channel_voice(byte: u8) -> bool {
        (0x80..0xF0).contains(&byte)
    }

    pub fn is_system_common(byte: u8) -> bool {
        (0xF0..0xF8).contains(&byte)
    }

    pub fn required_data_len(status: u8) -> Option<usize> {
        match status & 0xF0 {
            0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => Some(2),
            0xC0 | 0xD0 => Some(1),
            0xF0 => match status {
                0xF1 | 0xF3 => Some(1),
                0xF2 => Some(2),
                0xF4 | 0xF5 | 0xF6 | 0xF7 => Some(0),
                _ => None,
            },
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamEvent {
    ChannelVoice { status: u8, data: Vec<u8> },
    SystemCommon { status: u8, data: Vec<u8> },
    SysEx { payload: Vec<u8>, terminated: bool },
    RealTime(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodecError {
    InvalidChannelStatus {
        byte: u8,
    },
    InvalidSystemCommonStatus {
        byte: u8,
    },
    InvalidRealtimeStatus {
        byte: u8,
    },
    UndefinedRealtimeRejected {
        byte: u8,
    },
    DataByteOutOfRange {
        byte: u8,
    },
    DataLengthMismatch {
        status: u8,
        want: usize,
        actual: usize,
    },
    OrphanDataByte {
        byte: u8,
    },
    SysExOverflow {
        limit: usize,
    },
    SysExUnfinished,
    RealtimeInterleaveForbidden {
        byte: u8,
    },
    ZeroBaudRate,
    RoundtripMismatch {
        index: usize,
    },
    RoundtripLengthMismatch {
        want: usize,
        actual: usize,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelStatus { byte } => {
                write!(
                    f,
                    "非法通道语音状态字节：0x{byte:02X}（有效范围 0x80–0xEF）"
                )
            }
            Self::InvalidSystemCommonStatus { byte } => {
                write!(
                    f,
                    "非法系统通用状态字节：0x{byte:02X}（有效范围 0xF1–0xF6）"
                )
            }
            Self::InvalidRealtimeStatus { byte } => {
                write!(
                    f,
                    "非法系统实时状态字节：0x{byte:02X}（有效范围 0xF8–0xFF）"
                )
            }
            Self::UndefinedRealtimeRejected { byte } => {
                write!(f, "已拒绝未定义的系统实时字节：0x{byte:02X}")
            }
            Self::DataByteOutOfRange { byte } => {
                write!(
                    f,
                    "数据字节越界：0x{byte:02X}（MSB 必须为 0，范围 0x00–0x7F）"
                )
            }
            Self::DataLengthMismatch {
                status,
                want,
                actual,
            } => {
                write!(
                    f,
                    "状态字节 0x{status:02X} 的数据长度不匹配：应为 {want}，实际为 {actual}"
                )
            }
            Self::OrphanDataByte { byte } => {
                write!(f, "遇到无运行状态上下文的孤立数据字节：0x{byte:02X}")
            }
            Self::SysExOverflow { limit } => {
                write!(f, "系统专有消息（SysEx）长度超过上限：{limit} 字节")
            }
            Self::SysExUnfinished => {
                write!(f, "系统专有消息（SysEx）缺少结束字节 0xF7")
            }
            Self::RealtimeInterleaveForbidden { byte } => {
                write!(f, "当前配置禁止实时字节插队透传：0x{byte:02X}")
            }
            Self::ZeroBaudRate => {
                write!(f, "波特率不能为零")
            }
            Self::RoundtripMismatch { index } => {
                write!(f, "编解码往返校验失败：第 {index} 条事件不一致")
            }
            Self::RoundtripLengthMismatch { want, actual } => {
                write!(
                    f,
                    "编解码往返校验失败：事件数量应为 {want}，实际为 {actual}"
                )
            }
        }
    }
}

impl Error for CodecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncoderConfig {
    pub enable_running_status: bool,
    pub allow_realtime_interleave: bool,
    pub drop_undefined_realtime: bool,
    pub max_running_status_run: usize,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            enable_running_status: true,
            allow_realtime_interleave: true,
            drop_undefined_realtime: false,
            max_running_status_run: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncoderMetrics {
    pub raw_bytes_total: u64,
    pub emitted_bytes_total: u64,
    pub status_bytes_omitted: u64,
    pub status_refreshes: u64,
    pub realtime_emitted: u64,
    pub realtime_dropped: u64,
    pub system_common_clears: u64,
    pub sysex_clears: u64,
    pub channel_histogram: BTreeMap<u8, u64>,
    pub realtime_histogram: BTreeMap<u8, u64>,
    pub observed_statuses: BTreeSet<u8>,
}

impl EncoderMetrics {
    pub fn bytes_saved(&self) -> u64 {
        self.raw_bytes_total
            .saturating_sub(self.emitted_bytes_total)
    }

    pub fn compression_ratio(&self) -> f64 {
        if self.raw_bytes_total == 0 {
            return 1.0;
        }
        self.emitted_bytes_total as f64 / self.raw_bytes_total as f64
    }
}

#[derive(Debug, Clone)]
pub struct RunningStatusEncoder {
    config: EncoderConfig,
    running_status: Option<u8>,
    run_count: usize,
    metrics: EncoderMetrics,
}

impl RunningStatusEncoder {
    pub fn new(config: EncoderConfig) -> Self {
        Self {
            config,
            running_status: None,
            run_count: 0,
            metrics: EncoderMetrics::default(),
        }
    }

    pub fn running_status(&self) -> Option<u8> {
        self.running_status
    }

    pub fn metrics(&self) -> &EncoderMetrics {
        &self.metrics
    }

    pub fn reset(&mut self) {
        self.running_status = None;
        self.run_count = 0;
    }

    fn validate_data_bytes(data: &[u8]) -> Result<(), CodecError> {
        for &b in data {
            if b >= 0x80 {
                return Err(CodecError::DataByteOutOfRange { byte: b });
            }
        }
        Ok(())
    }

    pub fn encode_channel_voice(&mut self, status: u8, data: &[u8]) -> Result<Vec<u8>, CodecError> {
        if !ByteKind::is_channel_voice(status) {
            return Err(CodecError::InvalidChannelStatus { byte: status });
        }
        let want = ByteKind::required_data_len(status)
            .ok_or(CodecError::InvalidChannelStatus { byte: status })?;
        if data.len() != want {
            return Err(CodecError::DataLengthMismatch {
                status,
                want,
                actual: data.len(),
            });
        }
        Self::validate_data_bytes(data)?;

        let mut out = Vec::with_capacity(data.len() + 1);
        let raw_len = (data.len() + 1) as u64;
        self.metrics.raw_bytes_total += raw_len;
        self.metrics.observed_statuses.insert(status);
        let ch = status & 0x0F;
        *self.metrics.channel_histogram.entry(ch).or_insert(0) += 1;

        let force_refresh = self.config.max_running_status_run > 0
            && self.run_count >= self.config.max_running_status_run;
        let can_compress = self.config.enable_running_status
            && self.running_status == Some(status)
            && !force_refresh;

        if can_compress {
            self.metrics.status_bytes_omitted += 1;
            self.run_count += 1;
        } else {
            if self.config.enable_running_status
                && self.running_status == Some(status)
                && force_refresh
            {
                self.metrics.status_refreshes += 1;
            }
            out.push(status);
            self.running_status = if self.config.enable_running_status {
                Some(status)
            } else {
                None
            };
            self.run_count = 1;
        }
        out.extend_from_slice(data);
        self.metrics.emitted_bytes_total += out.len() as u64;
        Ok(out)
    }

    pub fn encode_system_common(&mut self, status: u8, data: &[u8]) -> Result<Vec<u8>, CodecError> {
        if !(0xF1..=0xF6).contains(&status) {
            return Err(CodecError::InvalidSystemCommonStatus { byte: status });
        }
        let want = ByteKind::required_data_len(status)
            .ok_or(CodecError::InvalidSystemCommonStatus { byte: status })?;
        if data.len() != want {
            return Err(CodecError::DataLengthMismatch {
                status,
                want,
                actual: data.len(),
            });
        }
        Self::validate_data_bytes(data)?;

        let mut out = Vec::with_capacity(data.len() + 1);
        out.push(status);
        out.extend_from_slice(data);
        if self.running_status.is_some() {
            self.metrics.system_common_clears += 1;
        }
        self.running_status = None;
        self.run_count = 0;
        self.metrics.observed_statuses.insert(status);
        self.metrics.raw_bytes_total += out.len() as u64;
        self.metrics.emitted_bytes_total += out.len() as u64;
        Ok(out)
    }

    pub fn encode_sysex(&mut self, payload: &[u8]) -> Result<Vec<u8>, CodecError> {
        Self::validate_data_bytes(payload)?;
        let mut out = Vec::with_capacity(payload.len() + 2);
        out.push(0xF0);
        out.extend_from_slice(payload);
        out.push(0xF7);
        if self.running_status.is_some() {
            self.metrics.sysex_clears += 1;
        }
        self.running_status = None;
        self.run_count = 0;
        self.metrics.observed_statuses.insert(0xF0);
        self.metrics.observed_statuses.insert(0xF7);
        self.metrics.raw_bytes_total += out.len() as u64;
        self.metrics.emitted_bytes_total += out.len() as u64;
        Ok(out)
    }

    pub fn encode_realtime(&mut self, status: u8) -> Result<Option<u8>, CodecError> {
        if !ByteKind::is_realtime(status) {
            return Err(CodecError::InvalidRealtimeStatus { byte: status });
        }
        if !self.config.allow_realtime_interleave {
            return Err(CodecError::RealtimeInterleaveForbidden { byte: status });
        }
        self.metrics.raw_bytes_total += 1;
        if self.config.drop_undefined_realtime && ByteKind::is_undefined_realtime(status) {
            self.metrics.realtime_dropped += 1;
            return Ok(None);
        }
        self.metrics.realtime_emitted += 1;
        self.metrics.emitted_bytes_total += 1;
        self.metrics.observed_statuses.insert(status);
        *self.metrics.realtime_histogram.entry(status).or_insert(0) += 1;
        Ok(Some(status))
    }

    pub fn encode_event(&mut self, event: &StreamEvent) -> Result<Vec<u8>, CodecError> {
        match event {
            StreamEvent::ChannelVoice { status, data } => self.encode_channel_voice(*status, data),
            StreamEvent::SystemCommon { status, data } => self.encode_system_common(*status, data),
            StreamEvent::SysEx {
                payload,
                terminated,
            } => {
                if !terminated {
                    return Err(CodecError::SysExUnfinished);
                }
                self.encode_sysex(payload)
            }
            StreamEvent::RealTime(byte) => match self.encode_realtime(*byte)? {
                Some(b) => Ok(vec![b]),
                None => Ok(Vec::new()),
            },
        }
    }

    pub fn encode_events(&mut self, events: &[StreamEvent]) -> Result<Vec<u8>, CodecError> {
        let mut out = Vec::new();
        for event in events {
            let chunk = self.encode_event(event)?;
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    }

    pub fn encode_with_interleaved_realtime(
        &mut self,
        payload_bytes: &[u8],
        interleave_plan: &BTreeMap<usize, Vec<u8>>,
    ) -> Result<Vec<u8>, CodecError> {
        let mut out = Vec::with_capacity(payload_bytes.len());
        for (idx, &b) in payload_bytes.iter().enumerate() {
            if let Some(rt_list) = interleave_plan.get(&idx) {
                for &rt in rt_list {
                    if let Some(emitted) = self.encode_realtime(rt)? {
                        out.push(emitted);
                    }
                }
            }
            out.push(b);
        }
        if let Some(rt_tail) = interleave_plan.get(&payload_bytes.len()) {
            for &rt in rt_tail {
                if let Some(emitted) = self.encode_realtime(rt)? {
                    out.push(emitted);
                }
            }
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderConfig {
    pub max_sysex_len: usize,
    pub reject_undefined_realtime: bool,
    pub strict_orphan_data: bool,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            max_sysex_len: 65536,
            reject_undefined_realtime: false,
            strict_orphan_data: false,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DecoderMetrics {
    pub bytes_processed: u64,
    pub channel_events: u64,
    pub system_common_events: u64,
    pub sysex_events: u64,
    pub realtime_events: u64,
    pub realtime_inside_channel: u64,
    pub realtime_inside_sysex: u64,
    pub orphan_data_bytes: u64,
    pub running_status_reuses: u64,
    pub aborted_sysex_count: u64,
    pub aborted_channel_count: u64,
    pub observed_realtime: BTreeSet<u8>,
}

#[derive(Debug, Clone)]
pub struct RunningStatusDecoder {
    config: DecoderConfig,
    running_status: Option<u8>,
    active_status: Option<u8>,
    data_buf: [u8; 2],
    data_len: usize,
    in_sysex: bool,
    sysex_buf: Vec<u8>,
    metrics: DecoderMetrics,
}

impl RunningStatusDecoder {
    pub fn new(config: DecoderConfig) -> Self {
        Self {
            config,
            running_status: None,
            active_status: None,
            data_buf: [0; 2],
            data_len: 0,
            in_sysex: false,
            sysex_buf: Vec::new(),
            metrics: DecoderMetrics::default(),
        }
    }

    pub fn running_status(&self) -> Option<u8> {
        self.running_status
    }

    pub fn in_sysex(&self) -> bool {
        self.in_sysex
    }

    pub fn metrics(&self) -> &DecoderMetrics {
        &self.metrics
    }

    pub fn reset(&mut self) {
        self.running_status = None;
        self.active_status = None;
        self.data_buf = [0; 2];
        self.data_len = 0;
        self.in_sysex = false;
        self.sysex_buf.clear();
    }

    pub fn feed_byte(&mut self, byte: u8) -> Result<Option<StreamEvent>, CodecError> {
        self.metrics.bytes_processed += 1;

        match ByteKind::classify(byte) {
            ByteKind::SystemRealTime(rt) => {
                if self.config.reject_undefined_realtime && ByteKind::is_undefined_realtime(rt) {
                    return Err(CodecError::UndefinedRealtimeRejected { byte: rt });
                }
                self.metrics.realtime_events += 1;
                self.metrics.observed_realtime.insert(rt);
                if self.in_sysex {
                    self.metrics.realtime_inside_sysex += 1;
                } else if self.active_status.is_some() && self.data_len > 0 {
                    self.metrics.realtime_inside_channel += 1;
                }
                Ok(Some(StreamEvent::RealTime(rt)))
            }
            ByteKind::SystemCommon(status) => {
                if status == 0xF0 {
                    if self.in_sysex {
                        self.metrics.aborted_sysex_count += 1;
                    }
                    if self.active_status.is_some() && self.data_len > 0 {
                        self.metrics.aborted_channel_count += 1;
                    }
                    self.in_sysex = true;
                    self.sysex_buf.clear();
                    self.running_status = None;
                    self.active_status = None;
                    self.data_len = 0;
                    Ok(None)
                } else if status == 0xF7 {
                    self.running_status = None;
                    self.active_status = None;
                    self.data_len = 0;
                    if self.in_sysex {
                        self.in_sysex = false;
                        let payload = std::mem::take(&mut self.sysex_buf);
                        self.metrics.sysex_events += 1;
                        Ok(Some(StreamEvent::SysEx {
                            payload,
                            terminated: true,
                        }))
                    } else {
                        Ok(None)
                    }
                } else {
                    if self.in_sysex {
                        self.in_sysex = false;
                        self.sysex_buf.clear();
                        self.metrics.aborted_sysex_count += 1;
                    }
                    if self.active_status.is_some() && self.data_len > 0 {
                        self.metrics.aborted_channel_count += 1;
                    }
                    self.running_status = None;
                    self.data_len = 0;
                    let want = match ByteKind::required_data_len(status) {
                        Some(n) => n,
                        None => 0,
                    };
                    if want == 0 {
                        self.active_status = None;
                        self.metrics.system_common_events += 1;
                        Ok(Some(StreamEvent::SystemCommon {
                            status,
                            data: Vec::new(),
                        }))
                    } else {
                        self.active_status = Some(status);
                        Ok(None)
                    }
                }
            }
            ByteKind::ChannelVoice(status) => {
                if self.in_sysex {
                    self.in_sysex = false;
                    self.sysex_buf.clear();
                    self.metrics.aborted_sysex_count += 1;
                }
                if self.active_status.is_some() && self.data_len > 0 {
                    self.metrics.aborted_channel_count += 1;
                }
                self.running_status = Some(status);
                self.active_status = Some(status);
                self.data_len = 0;
                Ok(None)
            }
            ByteKind::Data(d) => {
                if self.in_sysex {
                    if self.sysex_buf.len() >= self.config.max_sysex_len {
                        self.in_sysex = false;
                        self.sysex_buf.clear();
                        return Err(CodecError::SysExOverflow {
                            limit: self.config.max_sysex_len,
                        });
                    }
                    self.sysex_buf.push(d);
                    return Ok(None);
                }

                let status = if let Some(st) = self.active_status {
                    st
                } else if let Some(rs) = self.running_status {
                    self.active_status = Some(rs);
                    self.metrics.running_status_reuses += 1;
                    rs
                } else {
                    self.metrics.orphan_data_bytes += 1;
                    if self.config.strict_orphan_data {
                        return Err(CodecError::OrphanDataByte { byte: d });
                    }
                    return Ok(None);
                };

                let want = match ByteKind::required_data_len(status) {
                    Some(n) => n,
                    None => 0,
                };
                if self.data_len < self.data_buf.len() {
                    self.data_buf[self.data_len] = d;
                    self.data_len += 1;
                }

                if self.data_len >= want {
                    let data = self.data_buf[..want].to_vec();
                    self.data_len = 0;
                    self.active_status = None;
                    if ByteKind::is_channel_voice(status) {
                        self.metrics.channel_events += 1;
                        Ok(Some(StreamEvent::ChannelVoice { status, data }))
                    } else {
                        self.metrics.system_common_events += 1;
                        Ok(Some(StreamEvent::SystemCommon { status, data }))
                    }
                } else {
                    Ok(None)
                }
            }
        }
    }

    pub fn feed_bytes(&mut self, bytes: &[u8]) -> Result<Vec<StreamEvent>, CodecError> {
        let mut events = Vec::new();
        for &b in bytes {
            if let Some(ev) = self.feed_byte(b)? {
                events.push(ev);
            }
        }
        Ok(events)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundtripReport {
    pub encoded_bytes: Vec<u8>,
    pub decoded_events: Vec<StreamEvent>,
    pub bytes_saved: u64,
    pub compression_ratio: f64,
    pub status_bytes_omitted: u64,
    pub realtime_events: u64,
}

pub fn verify_roundtrip(
    events: &[StreamEvent],
    enc_cfg: EncoderConfig,
    dec_cfg: DecoderConfig,
) -> Result<RoundtripReport, CodecError> {
    let mut encoder = RunningStatusEncoder::new(enc_cfg);
    let encoded_bytes = encoder.encode_events(events)?;
    let mut decoder = RunningStatusDecoder::new(dec_cfg);
    let decoded_events = decoder.feed_bytes(&encoded_bytes)?;

    if decoded_events.len() != events.len() {
        return Err(CodecError::RoundtripLengthMismatch {
            want: events.len(),
            actual: decoded_events.len(),
        });
    }
    for (idx, (want, actual)) in events.iter().zip(decoded_events.iter()).enumerate() {
        if want != actual {
            return Err(CodecError::RoundtripMismatch { index: idx });
        }
    }

    Ok(RoundtripReport {
        encoded_bytes,
        decoded_events,
        bytes_saved: encoder.metrics().bytes_saved(),
        compression_ratio: encoder.metrics().compression_ratio(),
        status_bytes_omitted: encoder.metrics().status_bytes_omitted,
        realtime_events: decoder.metrics().realtime_events,
    })
}

pub fn realtime_wire_delay_micros(byte_count: u64, baud_rate: u32) -> Result<u64, CodecError> {
    if baud_rate == 0 {
        return Err(CodecError::ZeroBaudRate);
    }
    let total_bits = byte_count.saturating_mul(10);
    let micros = total_bits
        .saturating_mul(1_000_000)
        .div_ceil(u64::from(baud_rate));
    Ok(micros)
}

pub fn extract_realtime_stream(wire_bytes: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut realtime = Vec::new();
    let mut payload = Vec::new();
    for &b in wire_bytes {
        if ByteKind::is_realtime(b) {
            realtime.push(b);
        } else {
            payload.push(b);
        }
    }
    (realtime, payload)
}

#[cfg(test)]
mod tests;
