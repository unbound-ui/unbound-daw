use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const DEFAULT_NAMESPACE: &str = "/unbound/live";
const DEFAULT_HEARTBEAT_INTERVAL_MS: u64 = 500;
const DEFAULT_DEGRADED_MISSED: u32 = 2;
const DEFAULT_DISCONNECT_MISSED: u32 = 5;
const DEFAULT_MAX_PACKET_BYTES: usize = 1024;
const DEFAULT_MAX_ENDPOINTS: usize = 16;
const MIN_HEARTBEAT_INTERVAL_MS: u64 = 50;
const MAX_HEARTBEAT_INTERVAL_MS: u64 = 30_000;
const MAX_PACKET_LIMIT_BYTES: usize = 65_507;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscTelemetryError {
    InvalidHeartbeatInterval {
        value_ms: u64,
    },
    InvalidTimeoutThreshold {
        detail: String,
    },
    InvalidThrottleInterval {
        channel: TelemetryChannel,
        value_ms: u64,
    },
    InvalidReconnectPolicy {
        detail: String,
    },
    InvalidAddressPattern {
        address: String,
    },
    InvalidEndpoint {
        detail: String,
    },
    EndpointNotFound {
        endpoint_id: String,
    },
    DuplicateEndpoint {
        endpoint_id: String,
    },
    InvalidTempo {
        bpm_bits: u64,
    },
    InvalidPosition {
        detail: String,
    },
    InvalidMeterValue {
        detail: String,
    },
    PayloadTooLarge {
        size_bytes: usize,
        max_bytes: usize,
    },
    InvalidPacketFormat {
        detail: String,
    },
    InvalidSequence {
        expected: u64,
        received: u64,
    },
    MaxEndpointsExceeded {
        max: usize,
    },
    NonFiniteMetric {
        field: String,
    },
}

impl fmt::Display for OscTelemetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHeartbeatInterval { value_ms } => {
                write!(
                    f,
                    "心跳间隔 {value_ms} 毫秒超出允许范围（{MIN_HEARTBEAT_INTERVAL_MS} 至 {MAX_HEARTBEAT_INTERVAL_MS} 毫秒）"
                )
            }
            Self::InvalidTimeoutThreshold { detail } => {
                write!(f, "心跳超时阈值配置无效：{detail}")
            }
            Self::InvalidThrottleInterval { channel, value_ms } => {
                write!(
                    f,
                    "通道 {} 节流间隔 {value_ms} 毫秒无效",
                    channel.label_zh()
                )
            }
            Self::InvalidReconnectPolicy { detail } => {
                write!(f, "断线重连策略配置无效：{detail}")
            }
            Self::InvalidAddressPattern { address } => {
                write!(f, "OSC 地址格式无效：{address}")
            }
            Self::InvalidEndpoint { detail } => {
                write!(f, "OSC 终端端点参数无效：{detail}")
            }
            Self::EndpointNotFound { endpoint_id } => {
                write!(f, "未找到指定 OSC 终端：{endpoint_id}")
            }
            Self::DuplicateEndpoint { endpoint_id } => {
                write!(f, "OSC 终端已存在：{endpoint_id}")
            }
            Self::InvalidTempo { bpm_bits } => {
                let bpm = f64::from_bits(*bpm_bits);
                write!(
                    f,
                    "速度值 {bpm:.2} BPM 超出允许范围（{MIN_BPM:.1} 至 {MAX_BPM:.1}）"
                )
            }
            Self::InvalidPosition { detail } => {
                write!(f, "节拍位置参数无效：{detail}")
            }
            Self::InvalidMeterValue { detail } => {
                write!(f, "轨道电平遥测值无效：{detail}")
            }
            Self::PayloadTooLarge {
                size_bytes,
                max_bytes,
            } => {
                write!(f, "OSC 报文长度 {size_bytes} 字节超过上限 {max_bytes} 字节")
            }
            Self::InvalidPacketFormat { detail } => {
                write!(f, "OSC 报文解码失败：{detail}")
            }
            Self::InvalidSequence { expected, received } => {
                write!(
                    f,
                    "心跳确认序号异常：期望不大于 {expected}，实际收到 {received}"
                )
            }
            Self::MaxEndpointsExceeded { max } => {
                write!(f, "已达 OSC 终端数量上限（{max}）")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "遥测字段 {field} 包含非有限浮点值")
            }
        }
    }
}

impl Error for OscTelemetryError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TelemetryChannel {
    Heartbeat,
    TransportState,
    BeatClock,
    TrackMeter,
    SetlistCue,
    FailoverAlert,
    SystemHealth,
}

impl TelemetryChannel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Heartbeat => "状态心跳",
            Self::TransportState => "走带状态",
            Self::BeatClock => "节拍时钟",
            Self::TrackMeter => "轨道电平",
            Self::SetlistCue => "曲目提示",
            Self::FailoverAlert => "冗余倒换告警",
            Self::SystemHealth => "系统健康",
        }
    }

    pub fn address_suffix(self) -> &'static str {
        match self {
            Self::Heartbeat => "/heartbeat",
            Self::TransportState => "/transport",
            Self::BeatClock => "/beat",
            Self::TrackMeter => "/track/meter",
            Self::SetlistCue => "/setlist/cue",
            Self::FailoverAlert => "/failover/alert",
            Self::SystemHealth => "/system/health",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionPhase {
    Disconnected,
    Connecting,
    Connected,
    Degraded,
    Reconnecting,
    Suspended,
}

impl ConnectionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disconnected => "已断开",
            Self::Connecting => "连接中",
            Self::Connected => "已连接",
            Self::Degraded => "响应降级",
            Self::Reconnecting => "重连中",
            Self::Suspended => "已挂起",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OscValue {
    Int(i32),
    Float(f32),
    Str(String),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BroadcastDecision {
    Send,
    Throttled { next_allowed_ms: u64 },
    SkippedUnchanged,
    DroppedDisconnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatSpec {
    pub interval_ms: u64,
    pub degraded_after_missed: u32,
    pub disconnect_after_missed: u32,
    pub require_ack: bool,
}

impl HeartbeatSpec {
    pub fn default_live() -> Self {
        Self {
            interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
            degraded_after_missed: DEFAULT_DEGRADED_MISSED,
            disconnect_after_missed: DEFAULT_DISCONNECT_MISSED,
            require_ack: true,
        }
    }

    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        if self.interval_ms < MIN_HEARTBEAT_INTERVAL_MS
            || self.interval_ms > MAX_HEARTBEAT_INTERVAL_MS
        {
            return Err(OscTelemetryError::InvalidHeartbeatInterval {
                value_ms: self.interval_ms,
            });
        }
        if self.degraded_after_missed == 0 {
            return Err(OscTelemetryError::InvalidTimeoutThreshold {
                detail: String::from("降级判定漏包次数必须大于 0"),
            });
        }
        if self.disconnect_after_missed <= self.degraded_after_missed {
            return Err(OscTelemetryError::InvalidTimeoutThreshold {
                detail: String::from("断线判定漏包次数必须大于降级判定漏包次数"),
            });
        }
        Ok(())
    }

    pub fn degraded_timeout_ms(&self) -> u64 {
        self.interval_ms
            .saturating_mul(u64::from(self.degraded_after_missed))
    }

    pub fn disconnect_timeout_ms(&self) -> u64 {
        self.interval_ms
            .saturating_mul(u64::from(self.disconnect_after_missed))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelThrottleSpec {
    pub channel: TelemetryChannel,
    pub min_interval_ms: u64,
    pub coalesce_pending: bool,
    pub epsilon_change: f32,
    pub max_burst_per_sec: u32,
}

impl ChannelThrottleSpec {
    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        if !self.epsilon_change.is_finite() || self.epsilon_change < 0.0 {
            return Err(OscTelemetryError::NonFiniteMetric {
                field: String::from("epsilon_change"),
            });
        }
        if self.min_interval_ms > 60_000 {
            return Err(OscTelemetryError::InvalidThrottleInterval {
                channel: self.channel,
                value_ms: self.min_interval_ms,
            });
        }
        if self.max_burst_per_sec == 0 {
            return Err(OscTelemetryError::InvalidThrottleInterval {
                channel: self.channel,
                value_ms: self.min_interval_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectPolicy {
    pub initial_backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub backoff_multiplier_percent: u32,
    pub max_retries: u32,
    pub jitter_percent: u32,
    pub reset_after_stable_ms: u64,
}

impl ReconnectPolicy {
    pub fn default_live() -> Self {
        Self {
            initial_backoff_ms: 250,
            max_backoff_ms: 15_000,
            backoff_multiplier_percent: 200,
            max_retries: 10,
            jitter_percent: 15,
            reset_after_stable_ms: 10_000,
        }
    }

    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        if self.initial_backoff_ms == 0 {
            return Err(OscTelemetryError::InvalidReconnectPolicy {
                detail: String::from("初始退避间隔必须大于 0 毫秒"),
            });
        }
        if self.max_backoff_ms < self.initial_backoff_ms {
            return Err(OscTelemetryError::InvalidReconnectPolicy {
                detail: String::from("最大退避间隔不能小于初始退避间隔"),
            });
        }
        if self.backoff_multiplier_percent < 100 || self.backoff_multiplier_percent > 500 {
            return Err(OscTelemetryError::InvalidReconnectPolicy {
                detail: String::from("退避倍率百分比必须在 100 至 500 之间"),
            });
        }
        if self.jitter_percent > 50 {
            return Err(OscTelemetryError::InvalidReconnectPolicy {
                detail: String::from("抖动百分比必须在 0 至 50 之间"),
            });
        }
        Ok(())
    }

    pub fn backoff_delay_ms(&self, attempt: u32, jitter_seed: u64) -> u64 {
        let mut delay = self.initial_backoff_ms;
        let steps = attempt.min(16);
        for _ in 0..steps {
            let scaled = (u128::from(delay) * u128::from(self.backoff_multiplier_percent)) / 100;
            delay = if scaled > u128::from(self.max_backoff_ms) {
                self.max_backoff_ms
            } else {
                scaled as u64
            };
        }
        if self.jitter_percent == 0 {
            return delay;
        }
        let jitter_range = (u128::from(delay) * u128::from(self.jitter_percent)) / 100;
        if jitter_range == 0 {
            return delay;
        }
        let span = jitter_range.saturating_mul(2).saturating_add(1);
        let offset = u128::from(jitter_seed) % span;
        let base = u128::from(delay).saturating_sub(jitter_range);
        let adjusted = base
            .saturating_add(offset)
            .min(u128::from(self.max_backoff_ms));
        adjusted.max(1) as u64
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeSpec {
    pub namespace_prefix: String,
    pub heartbeat: HeartbeatSpec,
    pub throttles: BTreeMap<TelemetryChannel, ChannelThrottleSpec>,
    pub reconnect: ReconnectPolicy,
    pub max_packet_bytes: usize,
    pub max_endpoints: usize,
}

impl BridgeSpec {
    pub fn default_live() -> Self {
        let mut throttles = BTreeMap::new();
        throttles.insert(
            TelemetryChannel::Heartbeat,
            ChannelThrottleSpec {
                channel: TelemetryChannel::Heartbeat,
                min_interval_ms: DEFAULT_HEARTBEAT_INTERVAL_MS,
                coalesce_pending: true,
                epsilon_change: 0.0,
                max_burst_per_sec: 4,
            },
        );
        throttles.insert(
            TelemetryChannel::TransportState,
            ChannelThrottleSpec {
                channel: TelemetryChannel::TransportState,
                min_interval_ms: 40,
                coalesce_pending: true,
                epsilon_change: 0.01,
                max_burst_per_sec: 30,
            },
        );
        throttles.insert(
            TelemetryChannel::BeatClock,
            ChannelThrottleSpec {
                channel: TelemetryChannel::BeatClock,
                min_interval_ms: 25,
                coalesce_pending: true,
                epsilon_change: 0.005,
                max_burst_per_sec: 50,
            },
        );
        throttles.insert(
            TelemetryChannel::TrackMeter,
            ChannelThrottleSpec {
                channel: TelemetryChannel::TrackMeter,
                min_interval_ms: 33,
                coalesce_pending: true,
                epsilon_change: 0.25,
                max_burst_per_sec: 35,
            },
        );
        throttles.insert(
            TelemetryChannel::SetlistCue,
            ChannelThrottleSpec {
                channel: TelemetryChannel::SetlistCue,
                min_interval_ms: 0,
                coalesce_pending: false,
                epsilon_change: 0.0,
                max_burst_per_sec: 20,
            },
        );
        throttles.insert(
            TelemetryChannel::FailoverAlert,
            ChannelThrottleSpec {
                channel: TelemetryChannel::FailoverAlert,
                min_interval_ms: 0,
                coalesce_pending: false,
                epsilon_change: 0.0,
                max_burst_per_sec: 20,
            },
        );
        throttles.insert(
            TelemetryChannel::SystemHealth,
            ChannelThrottleSpec {
                channel: TelemetryChannel::SystemHealth,
                min_interval_ms: 250,
                coalesce_pending: true,
                epsilon_change: 0.5,
                max_burst_per_sec: 10,
            },
        );
        Self {
            namespace_prefix: String::from(DEFAULT_NAMESPACE),
            heartbeat: HeartbeatSpec::default_live(),
            throttles,
            reconnect: ReconnectPolicy::default_live(),
            max_packet_bytes: DEFAULT_MAX_PACKET_BYTES,
            max_endpoints: DEFAULT_MAX_ENDPOINTS,
        }
    }

    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        validate_osc_address(&self.namespace_prefix)?;
        self.heartbeat.validate()?;
        self.reconnect.validate()?;
        if self.max_packet_bytes < 64 || self.max_packet_bytes > MAX_PACKET_LIMIT_BYTES {
            return Err(OscTelemetryError::PayloadTooLarge {
                size_bytes: self.max_packet_bytes,
                max_bytes: MAX_PACKET_LIMIT_BYTES,
            });
        }
        if self.max_endpoints == 0 || self.max_endpoints > 128 {
            return Err(OscTelemetryError::InvalidEndpoint {
                detail: String::from("终端数量上限必须在 1 至 128 之间"),
            });
        }
        for spec in self.throttles.values() {
            spec.validate()?;
        }
        Ok(())
    }

    pub fn channel_address(&self, channel: TelemetryChannel) -> String {
        let trimmed = self.namespace_prefix.trim_end_matches('/');
        format!("{trimmed}{}", channel.address_suffix())
    }
}

pub fn validate_osc_address(address: &str) -> Result<(), OscTelemetryError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscTelemetryError::InvalidAddressPattern {
            address: address.to_owned(),
        });
    }
    if address
        .bytes()
        .any(|b| b == 0 || b == b' ' || b > 126 || b < 33)
    {
        return Err(OscTelemetryError::InvalidAddressPattern {
            address: address.to_owned(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscPacket {
    pub address: String,
    pub args: Vec<OscValue>,
    pub sequence: u64,
    pub timestamp_ms: u64,
}

fn push_osc_string(out: &mut Vec<u8>, value: &str) {
    out.extend_from_slice(value.as_bytes());
    out.push(0);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

fn read_osc_string(bytes: &[u8], cursor: &mut usize) -> Result<String, OscTelemetryError> {
    if *cursor >= bytes.len() {
        return Err(OscTelemetryError::InvalidPacketFormat {
            detail: String::from("读取 OSC 字符串时提前到达末尾"),
        });
    }
    let slice = &bytes[*cursor..];
    let Some(nul_pos) = slice.iter().position(|b| *b == 0) else {
        return Err(OscTelemetryError::InvalidPacketFormat {
            detail: String::from("OSC 字符串缺少空终止符"),
        });
    };
    let text = std::str::from_utf8(&slice[..nul_pos]).map_err(|_| {
        OscTelemetryError::InvalidPacketFormat {
            detail: String::from("OSC 字符串包含非法 UTF-8 字节"),
        }
    })?;
    let padded_len = (nul_pos + 1).div_ceil(4) * 4;
    if *cursor + padded_len > bytes.len() {
        return Err(OscTelemetryError::InvalidPacketFormat {
            detail: String::from("OSC 字符串对齐填充字节不完整"),
        });
    }
    *cursor += padded_len;
    Ok(text.to_owned())
}

pub fn encode_osc_packet(
    packet: &OscPacket,
    max_bytes: usize,
) -> Result<Vec<u8>, OscTelemetryError> {
    validate_osc_address(&packet.address)?;
    let mut out = Vec::with_capacity(64);
    push_osc_string(&mut out, &packet.address);
    let mut tags = String::with_capacity(packet.args.len() + 1);
    tags.push(',');
    for arg in &packet.args {
        match arg {
            OscValue::Int(_) => tags.push('i'),
            OscValue::Float(v) => {
                if !v.is_finite() {
                    return Err(OscTelemetryError::NonFiniteMetric {
                        field: packet.address.clone(),
                    });
                }
                tags.push('f');
            }
            OscValue::Str(_) => tags.push('s'),
            OscValue::Bool(true) => tags.push('T'),
            OscValue::Bool(false) => tags.push('F'),
        }
    }
    push_osc_string(&mut out, &tags);
    for arg in &packet.args {
        match arg {
            OscValue::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscValue::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
            OscValue::Str(s) => {
                if s.bytes().any(|b| b == 0) {
                    return Err(OscTelemetryError::InvalidPacketFormat {
                        detail: String::from("字符串参数不能包含空字节"),
                    });
                }
                push_osc_string(&mut out, s);
            }
            OscValue::Bool(_) => {}
        }
    }
    if out.len() > max_bytes {
        return Err(OscTelemetryError::PayloadTooLarge {
            size_bytes: out.len(),
            max_bytes,
        });
    }
    Ok(out)
}

pub fn decode_osc_packet(bytes: &[u8]) -> Result<OscPacket, OscTelemetryError> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return Err(OscTelemetryError::InvalidPacketFormat {
            detail: String::from("OSC 报文长度必须为正且按 4 字节对齐"),
        });
    }
    let mut cursor = 0usize;
    let address = read_osc_string(bytes, &mut cursor)?;
    validate_osc_address(&address)?;
    let tags = read_osc_string(bytes, &mut cursor)?;
    let Some(tag_body) = tags.strip_prefix(',') else {
        return Err(OscTelemetryError::InvalidPacketFormat {
            detail: String::from("OSC 类型标签缺少前导逗号"),
        });
    };
    let mut args = Vec::with_capacity(tag_body.len());
    for tag in tag_body.chars() {
        match tag {
            'i' => {
                if cursor + 4 > bytes.len() {
                    return Err(OscTelemetryError::InvalidPacketFormat {
                        detail: String::from("OSC 整型参数字节不足"),
                    });
                }
                let raw = [
                    bytes[cursor],
                    bytes[cursor + 1],
                    bytes[cursor + 2],
                    bytes[cursor + 3],
                ];
                cursor += 4;
                args.push(OscValue::Int(i32::from_be_bytes(raw)));
            }
            'f' => {
                if cursor + 4 > bytes.len() {
                    return Err(OscTelemetryError::InvalidPacketFormat {
                        detail: String::from("OSC 浮点参数字节不足"),
                    });
                }
                let raw = [
                    bytes[cursor],
                    bytes[cursor + 1],
                    bytes[cursor + 2],
                    bytes[cursor + 3],
                ];
                cursor += 4;
                let value = f32::from_be_bytes(raw);
                if !value.is_finite() {
                    return Err(OscTelemetryError::NonFiniteMetric {
                        field: address.clone(),
                    });
                }
                args.push(OscValue::Float(value));
            }
            's' => {
                let s = read_osc_string(bytes, &mut cursor)?;
                args.push(OscValue::Str(s));
            }
            'T' => args.push(OscValue::Bool(true)),
            'F' => args.push(OscValue::Bool(false)),
            other => {
                return Err(OscTelemetryError::InvalidPacketFormat {
                    detail: format!("不支持的 OSC 类型标签：{other}"),
                });
            }
        }
    }
    Ok(OscPacket {
        address,
        args,
        sequence: 0,
        timestamp_ms: 0,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportSnapshot {
    pub is_playing: bool,
    pub bpm: f64,
    pub bar: u32,
    pub beat: u32,
    pub beat_phase: f32,
    pub active_song_index: u32,
    pub active_song_title: String,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
}

impl TransportSnapshot {
    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(OscTelemetryError::InvalidTempo {
                bpm_bits: self.bpm.to_bits(),
            });
        }
        if !self.beat_phase.is_finite() || self.beat_phase < 0.0 || self.beat_phase >= 1.0 {
            return Err(OscTelemetryError::InvalidPosition {
                detail: String::from("拍内相位必须位于 [0.0, 1.0) 区间"),
            });
        }
        if self.time_sig_num == 0 || self.time_sig_den == 0 || !self.time_sig_den.is_power_of_two()
        {
            return Err(OscTelemetryError::InvalidPosition {
                detail: String::from("拍号分子须大于 0 且分母须为 2 的幂"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackMeterSnapshot {
    pub track_id: u32,
    pub peak_db: f32,
    pub rms_db: f32,
    pub muted: bool,
    pub clipped: bool,
}

impl TrackMeterSnapshot {
    pub fn validate(&self) -> Result<(), OscTelemetryError> {
        if !self.peak_db.is_finite() {
            return Err(OscTelemetryError::NonFiniteMetric {
                field: String::from("peak_db"),
            });
        }
        if !self.rms_db.is_finite() {
            return Err(OscTelemetryError::NonFiniteMetric {
                field: String::from("rms_db"),
            });
        }
        if self.peak_db < -144.0 || self.peak_db > 24.0 {
            return Err(OscTelemetryError::InvalidMeterValue {
                detail: format!("峰值电平 {:.2} dB 超出允许范围", self.peak_db),
            });
        }
        if self.rms_db < -144.0 || self.rms_db > 24.0 {
            return Err(OscTelemetryError::InvalidMeterValue {
                detail: format!("有效值电平 {:.2} dB 超出允许范围", self.rms_db),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EndpointState {
    pub endpoint_id: String,
    pub host: String,
    pub port: u16,
    pub phase: ConnectionPhase,
    pub last_heartbeat_tx_ms: Option<u64>,
    pub last_heartbeat_rx_ms: Option<u64>,
    pub last_ack_sequence: u64,
    pub missed_heartbeats: u32,
    pub connected_since_ms: Option<u64>,
    pub reconnect_attempt: u32,
    pub next_reconnect_ms: Option<u64>,
    pub tx_sequence: u64,
    pub tx_packets: u64,
    pub tx_bytes: u64,
    pub throttled_count: u64,
    pub dropped_count: u64,
    pub reconnect_count: u64,
    pub last_rtt_ms: Option<u64>,
    pub last_sent_ms: BTreeMap<TelemetryChannel, u64>,
    pub last_track_meters: BTreeMap<u32, TrackMeterSnapshot>,
}

impl EndpointState {
    fn new(endpoint_id: String, host: String, port: u16, now_ms: u64) -> Self {
        Self {
            endpoint_id,
            host,
            port,
            phase: ConnectionPhase::Connected,
            last_heartbeat_tx_ms: None,
            last_heartbeat_rx_ms: Some(now_ms),
            last_ack_sequence: 0,
            missed_heartbeats: 0,
            connected_since_ms: Some(now_ms),
            reconnect_attempt: 0,
            next_reconnect_ms: None,
            tx_sequence: 0,
            tx_packets: 0,
            tx_bytes: 0,
            throttled_count: 0,
            dropped_count: 0,
            reconnect_count: 0,
            last_rtt_ms: None,
            last_sent_ms: BTreeMap::new(),
            last_track_meters: BTreeMap::new(),
        }
    }

    fn is_routable(&self) -> bool {
        matches!(
            self.phase,
            ConnectionPhase::Connected | ConnectionPhase::Degraded
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BridgeOutboundAction {
    SendHeartbeat {
        endpoint_id: String,
        packet: OscPacket,
        encoded: Vec<u8>,
    },
    PhaseChanged {
        endpoint_id: String,
        from: ConnectionPhase,
        to: ConnectionPhase,
        reason: String,
    },
    AttemptReconnect {
        endpoint_id: String,
        attempt: u32,
        next_backoff_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeDispatchResult {
    pub endpoint_id: String,
    pub channel: TelemetryChannel,
    pub decision: BroadcastDecision,
    pub encoded: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeSummary {
    pub total_endpoints: usize,
    pub connected_endpoints: usize,
    pub degraded_endpoints: usize,
    pub reconnecting_endpoints: usize,
    pub suspended_endpoints: usize,
    pub total_tx_packets: u64,
    pub total_tx_bytes: u64,
    pub total_throttled: u64,
    pub total_dropped: u64,
}

#[derive(Debug, Clone)]
pub struct LiveOscTelemetryBridge {
    spec: BridgeSpec,
    endpoints: BTreeMap<String, EndpointState>,
    last_transport: Option<TransportSnapshot>,
}

impl LiveOscTelemetryBridge {
    pub fn new(spec: BridgeSpec) -> Result<Self, OscTelemetryError> {
        spec.validate()?;
        Ok(Self {
            spec,
            endpoints: BTreeMap::new(),
            last_transport: None,
        })
    }

    pub fn spec(&self) -> &BridgeSpec {
        &self.spec
    }

    pub fn register_endpoint(
        &mut self,
        endpoint_id: impl Into<String>,
        host: impl Into<String>,
        port: u16,
        now_ms: u64,
    ) -> Result<(), OscTelemetryError> {
        let id = endpoint_id.into();
        let addr = host.into();
        if id.trim().is_empty() {
            return Err(OscTelemetryError::InvalidEndpoint {
                detail: String::from("终端标识不能为空"),
            });
        }
        if addr.trim().is_empty() || port == 0 {
            return Err(OscTelemetryError::InvalidEndpoint {
                detail: String::from("主机地址不能为空且端口必须大于 0"),
            });
        }
        if self.endpoints.contains_key(&id) {
            return Err(OscTelemetryError::DuplicateEndpoint { endpoint_id: id });
        }
        if self.endpoints.len() >= self.spec.max_endpoints {
            return Err(OscTelemetryError::MaxEndpointsExceeded {
                max: self.spec.max_endpoints,
            });
        }
        let state = EndpointState::new(id.clone(), addr, port, now_ms);
        self.endpoints.insert(id, state);
        Ok(())
    }

    pub fn unregister_endpoint(&mut self, endpoint_id: &str) -> Result<(), OscTelemetryError> {
        if self.endpoints.remove(endpoint_id).is_none() {
            return Err(OscTelemetryError::EndpointNotFound {
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        Ok(())
    }

    pub fn endpoint_state(&self, endpoint_id: &str) -> Option<&EndpointState> {
        self.endpoints.get(endpoint_id)
    }

    pub fn on_heartbeat_ack(
        &mut self,
        endpoint_id: &str,
        sequence: u64,
        now_ms: u64,
    ) -> Result<(), OscTelemetryError> {
        let Some(state) = self.endpoints.get_mut(endpoint_id) else {
            return Err(OscTelemetryError::EndpointNotFound {
                endpoint_id: endpoint_id.to_owned(),
            });
        };
        if sequence > state.tx_sequence {
            return Err(OscTelemetryError::InvalidSequence {
                expected: state.tx_sequence,
                received: sequence,
            });
        }
        state.last_ack_sequence = sequence.max(state.last_ack_sequence);
        state.last_heartbeat_rx_ms = Some(now_ms);
        state.missed_heartbeats = 0;
        if let Some(tx_ms) = state.last_heartbeat_tx_ms {
            state.last_rtt_ms = Some(now_ms.saturating_sub(tx_ms));
        }
        if state.phase == ConnectionPhase::Degraded {
            state.phase = ConnectionPhase::Connected;
        }
        Ok(())
    }

    pub fn mark_connect_succeeded(
        &mut self,
        endpoint_id: &str,
        now_ms: u64,
    ) -> Result<(), OscTelemetryError> {
        let Some(state) = self.endpoints.get_mut(endpoint_id) else {
            return Err(OscTelemetryError::EndpointNotFound {
                endpoint_id: endpoint_id.to_owned(),
            });
        };
        state.phase = ConnectionPhase::Connected;
        state.connected_since_ms = Some(now_ms);
        state.last_heartbeat_rx_ms = Some(now_ms);
        state.missed_heartbeats = 0;
        state.next_reconnect_ms = None;
        Ok(())
    }

    pub fn mark_connect_failed(
        &mut self,
        endpoint_id: &str,
        now_ms: u64,
    ) -> Result<(), OscTelemetryError> {
        let Some(state) = self.endpoints.get_mut(endpoint_id) else {
            return Err(OscTelemetryError::EndpointNotFound {
                endpoint_id: endpoint_id.to_owned(),
            });
        };
        state.reconnect_attempt = state.reconnect_attempt.saturating_add(1);
        if state.reconnect_attempt > self.spec.reconnect.max_retries {
            state.phase = ConnectionPhase::Suspended;
            state.next_reconnect_ms = None;
        } else {
            state.phase = ConnectionPhase::Reconnecting;
            let delay = self.spec.reconnect.backoff_delay_ms(
                state.reconnect_attempt - 1,
                now_ms.wrapping_add(u64::from(state.port)),
            );
            state.next_reconnect_ms = Some(now_ms.saturating_add(delay));
        }
        Ok(())
    }

    pub fn on_tick(&mut self, now_ms: u64) -> Vec<BridgeOutboundAction> {
        let mut actions = Vec::new();
        let hb_interval = self.spec.heartbeat.interval_ms;
        let degraded_ms = self.spec.heartbeat.degraded_timeout_ms();
        let disconnect_ms = self.spec.heartbeat.disconnect_timeout_ms();
        let address = self.spec.channel_address(TelemetryChannel::Heartbeat);
        let max_packet_bytes = self.spec.max_packet_bytes;
        let reconnect_policy = self.spec.reconnect.clone();

        for state in self.endpoints.values_mut() {
            match state.phase {
                ConnectionPhase::Connected | ConnectionPhase::Degraded => {
                    if let Some(connected_at) = state.connected_since_ms
                        && now_ms.saturating_sub(connected_at)
                            >= reconnect_policy.reset_after_stable_ms
                        && state.phase == ConnectionPhase::Connected
                    {
                        state.reconnect_attempt = 0;
                    }

                    if self.spec.heartbeat.require_ack
                        && let Some(last_rx) = state.last_heartbeat_rx_ms
                    {
                        let silence_ms = now_ms.saturating_sub(last_rx);
                        state.missed_heartbeats = (silence_ms / hb_interval) as u32;
                        if silence_ms >= disconnect_ms {
                            let from = state.phase;
                            state.phase = ConnectionPhase::Reconnecting;
                            state.connected_since_ms = None;
                            state.reconnect_count = state.reconnect_count.saturating_add(1);
                            let delay =
                                reconnect_policy.backoff_delay_ms(state.reconnect_attempt, now_ms);
                            state.next_reconnect_ms = Some(now_ms.saturating_add(delay));
                            actions.push(BridgeOutboundAction::PhaseChanged {
                                endpoint_id: state.endpoint_id.clone(),
                                from,
                                to: ConnectionPhase::Reconnecting,
                                reason: format!("连续 {} 毫秒未收到心跳确认", silence_ms),
                            });
                            continue;
                        } else if silence_ms >= degraded_ms
                            && state.phase == ConnectionPhase::Connected
                        {
                            state.phase = ConnectionPhase::Degraded;
                            actions.push(BridgeOutboundAction::PhaseChanged {
                                endpoint_id: state.endpoint_id.clone(),
                                from: ConnectionPhase::Connected,
                                to: ConnectionPhase::Degraded,
                                reason: format!("心跳响应延迟已达 {} 毫秒", silence_ms),
                            });
                        }
                    }

                    let due = match state.last_heartbeat_tx_ms {
                        None => true,
                        Some(last_tx) => now_ms.saturating_sub(last_tx) >= hb_interval,
                    };
                    if due {
                        state.tx_sequence = state.tx_sequence.saturating_add(1);
                        let seq = state.tx_sequence;
                        let packet = OscPacket {
                            address: address.clone(),
                            args: vec![
                                OscValue::Int(seq as i32),
                                OscValue::Str(state.endpoint_id.clone()),
                                OscValue::Bool(state.phase == ConnectionPhase::Connected),
                            ],
                            sequence: seq,
                            timestamp_ms: now_ms,
                        };
                        if let Ok(encoded) = encode_osc_packet(&packet, max_packet_bytes) {
                            state.last_heartbeat_tx_ms = Some(now_ms);
                            state
                                .last_sent_ms
                                .insert(TelemetryChannel::Heartbeat, now_ms);
                            state.tx_packets = state.tx_packets.saturating_add(1);
                            state.tx_bytes = state.tx_bytes.saturating_add(encoded.len() as u64);
                            actions.push(BridgeOutboundAction::SendHeartbeat {
                                endpoint_id: state.endpoint_id.clone(),
                                packet,
                                encoded,
                            });
                        }
                    }
                }
                ConnectionPhase::Reconnecting => {
                    if let Some(next_at) = state.next_reconnect_ms
                        && now_ms >= next_at
                    {
                        let attempt = state.reconnect_attempt.saturating_add(1);
                        let next_backoff = reconnect_policy.backoff_delay_ms(attempt, now_ms);
                        state.next_reconnect_ms = Some(now_ms.saturating_add(next_backoff));
                        actions.push(BridgeOutboundAction::AttemptReconnect {
                            endpoint_id: state.endpoint_id.clone(),
                            attempt,
                            next_backoff_ms: next_backoff,
                        });
                    }
                }
                ConnectionPhase::Disconnected
                | ConnectionPhase::Connecting
                | ConnectionPhase::Suspended => {}
            }
        }
        actions
    }

    fn channel_min_interval(&self, channel: TelemetryChannel) -> u64 {
        self.spec
            .throttles
            .get(&channel)
            .map(|t| t.min_interval_ms)
            .unwrap_or(0)
    }

    fn channel_epsilon(&self, channel: TelemetryChannel) -> f32 {
        self.spec
            .throttles
            .get(&channel)
            .map(|t| t.epsilon_change)
            .unwrap_or(0.0)
    }

    pub fn submit_transport(
        &mut self,
        snapshot: &TransportSnapshot,
        now_ms: u64,
    ) -> Result<Vec<BridgeDispatchResult>, OscTelemetryError> {
        snapshot.validate()?;
        let channel = TelemetryChannel::TransportState;
        let min_interval = self.channel_min_interval(channel);
        let epsilon = self.channel_epsilon(channel);
        let unchanged = match &self.last_transport {
            Some(prev) => {
                prev.is_playing == snapshot.is_playing
                    && prev.bar == snapshot.bar
                    && prev.beat == snapshot.beat
                    && prev.active_song_index == snapshot.active_song_index
                    && prev.active_song_title == snapshot.active_song_title
                    && prev.time_sig_num == snapshot.time_sig_num
                    && prev.time_sig_den == snapshot.time_sig_den
                    && (prev.bpm - snapshot.bpm).abs() < f64::from(epsilon)
                    && (prev.beat_phase - snapshot.beat_phase).abs() < epsilon
            }
            None => false,
        };
        let address = self.spec.channel_address(channel);
        let args = vec![
            OscValue::Bool(snapshot.is_playing),
            OscValue::Float(snapshot.bpm as f32),
            OscValue::Int(snapshot.bar as i32),
            OscValue::Int(snapshot.beat as i32),
            OscValue::Float(snapshot.beat_phase),
            OscValue::Int(snapshot.active_song_index as i32),
            OscValue::Str(snapshot.active_song_title.clone()),
            OscValue::Int(i32::from(snapshot.time_sig_num)),
            OscValue::Int(i32::from(snapshot.time_sig_den)),
        ];
        let results =
            self.dispatch_channel(channel, &address, &args, min_interval, unchanged, now_ms)?;
        self.last_transport = Some(snapshot.clone());
        Ok(results)
    }

    pub fn submit_track_meter(
        &mut self,
        snapshot: &TrackMeterSnapshot,
        now_ms: u64,
    ) -> Result<Vec<BridgeDispatchResult>, OscTelemetryError> {
        snapshot.validate()?;
        let channel = TelemetryChannel::TrackMeter;
        let min_interval = self.channel_min_interval(channel);
        let epsilon = self.channel_epsilon(channel);
        let address = self.spec.channel_address(channel);
        let max_bytes = self.spec.max_packet_bytes;
        let mut results = Vec::with_capacity(self.endpoints.len());

        for state in self.endpoints.values_mut() {
            if !state.is_routable() {
                state.dropped_count = state.dropped_count.saturating_add(1);
                results.push(BridgeDispatchResult {
                    endpoint_id: state.endpoint_id.clone(),
                    channel,
                    decision: BroadcastDecision::DroppedDisconnected,
                    encoded: None,
                });
                continue;
            }
            if let Some(last_sent) = state.last_sent_ms.get(&channel) {
                let elapsed = now_ms.saturating_sub(*last_sent);
                if elapsed < min_interval {
                    state.throttled_count = state.throttled_count.saturating_add(1);
                    results.push(BridgeDispatchResult {
                        endpoint_id: state.endpoint_id.clone(),
                        channel,
                        decision: BroadcastDecision::Throttled {
                            next_allowed_ms: last_sent.saturating_add(min_interval),
                        },
                        encoded: None,
                    });
                    continue;
                }
            }
            if let Some(prev) = state.last_track_meters.get(&snapshot.track_id)
                && prev.muted == snapshot.muted
                && prev.clipped == snapshot.clipped
                && (prev.peak_db - snapshot.peak_db).abs() < epsilon
                && (prev.rms_db - snapshot.rms_db).abs() < epsilon
            {
                results.push(BridgeDispatchResult {
                    endpoint_id: state.endpoint_id.clone(),
                    channel,
                    decision: BroadcastDecision::SkippedUnchanged,
                    encoded: None,
                });
                continue;
            }

            state.tx_sequence = state.tx_sequence.saturating_add(1);
            let packet = OscPacket {
                address: address.clone(),
                args: vec![
                    OscValue::Int(snapshot.track_id as i32),
                    OscValue::Float(snapshot.peak_db),
                    OscValue::Float(snapshot.rms_db),
                    OscValue::Bool(snapshot.muted),
                    OscValue::Bool(snapshot.clipped),
                ],
                sequence: state.tx_sequence,
                timestamp_ms: now_ms,
            };
            let encoded = encode_osc_packet(&packet, max_bytes)?;
            state.last_sent_ms.insert(channel, now_ms);
            state
                .last_track_meters
                .insert(snapshot.track_id, snapshot.clone());
            state.tx_packets = state.tx_packets.saturating_add(1);
            state.tx_bytes = state.tx_bytes.saturating_add(encoded.len() as u64);
            results.push(BridgeDispatchResult {
                endpoint_id: state.endpoint_id.clone(),
                channel,
                decision: BroadcastDecision::Send,
                encoded: Some(encoded),
            });
        }
        Ok(results)
    }

    pub fn submit_setlist_cue(
        &mut self,
        song_index: u32,
        cue_name: &str,
        now_ms: u64,
    ) -> Result<Vec<BridgeDispatchResult>, OscTelemetryError> {
        let channel = TelemetryChannel::SetlistCue;
        let min_interval = self.channel_min_interval(channel);
        let address = self.spec.channel_address(channel);
        let args = vec![
            OscValue::Int(song_index as i32),
            OscValue::Str(cue_name.to_owned()),
        ];
        self.dispatch_channel(channel, &address, &args, min_interval, false, now_ms)
    }

    pub fn submit_failover_alert(
        &mut self,
        reason_code: &str,
        standby_active: bool,
        now_ms: u64,
    ) -> Result<Vec<BridgeDispatchResult>, OscTelemetryError> {
        let channel = TelemetryChannel::FailoverAlert;
        let min_interval = self.channel_min_interval(channel);
        let address = self.spec.channel_address(channel);
        let args = vec![
            OscValue::Str(reason_code.to_owned()),
            OscValue::Bool(standby_active),
        ];
        self.dispatch_channel(channel, &address, &args, min_interval, false, now_ms)
    }

    fn dispatch_channel(
        &mut self,
        channel: TelemetryChannel,
        address: &str,
        args: &[OscValue],
        min_interval: u64,
        unchanged: bool,
        now_ms: u64,
    ) -> Result<Vec<BridgeDispatchResult>, OscTelemetryError> {
        let max_bytes = self.spec.max_packet_bytes;
        let mut results = Vec::with_capacity(self.endpoints.len());

        for state in self.endpoints.values_mut() {
            if !state.is_routable() {
                state.dropped_count = state.dropped_count.saturating_add(1);
                results.push(BridgeDispatchResult {
                    endpoint_id: state.endpoint_id.clone(),
                    channel,
                    decision: BroadcastDecision::DroppedDisconnected,
                    encoded: None,
                });
                continue;
            }
            if min_interval > 0
                && let Some(last_sent) = state.last_sent_ms.get(&channel)
            {
                let elapsed = now_ms.saturating_sub(*last_sent);
                if elapsed < min_interval {
                    state.throttled_count = state.throttled_count.saturating_add(1);
                    results.push(BridgeDispatchResult {
                        endpoint_id: state.endpoint_id.clone(),
                        channel,
                        decision: BroadcastDecision::Throttled {
                            next_allowed_ms: last_sent.saturating_add(min_interval),
                        },
                        encoded: None,
                    });
                    continue;
                }
            }
            if unchanged {
                results.push(BridgeDispatchResult {
                    endpoint_id: state.endpoint_id.clone(),
                    channel,
                    decision: BroadcastDecision::SkippedUnchanged,
                    encoded: None,
                });
                continue;
            }

            state.tx_sequence = state.tx_sequence.saturating_add(1);
            let packet = OscPacket {
                address: address.to_owned(),
                args: args.to_vec(),
                sequence: state.tx_sequence,
                timestamp_ms: now_ms,
            };
            let encoded = encode_osc_packet(&packet, max_bytes)?;
            state.last_sent_ms.insert(channel, now_ms);
            state.tx_packets = state.tx_packets.saturating_add(1);
            state.tx_bytes = state.tx_bytes.saturating_add(encoded.len() as u64);
            results.push(BridgeDispatchResult {
                endpoint_id: state.endpoint_id.clone(),
                channel,
                decision: BroadcastDecision::Send,
                encoded: Some(encoded),
            });
        }
        Ok(results)
    }

    pub fn summary(&self) -> BridgeSummary {
        let mut connected_endpoints = 0usize;
        let mut degraded_endpoints = 0usize;
        let mut reconnecting_endpoints = 0usize;
        let mut suspended_endpoints = 0usize;
        let mut total_tx_packets = 0u64;
        let mut total_tx_bytes = 0u64;
        let mut total_throttled = 0u64;
        let mut total_dropped = 0u64;

        for state in self.endpoints.values() {
            match state.phase {
                ConnectionPhase::Connected => connected_endpoints += 1,
                ConnectionPhase::Degraded => degraded_endpoints += 1,
                ConnectionPhase::Reconnecting => reconnecting_endpoints += 1,
                ConnectionPhase::Suspended => suspended_endpoints += 1,
                ConnectionPhase::Disconnected | ConnectionPhase::Connecting => {}
            }
            total_tx_packets = total_tx_packets.saturating_add(state.tx_packets);
            total_tx_bytes = total_tx_bytes.saturating_add(state.tx_bytes);
            total_throttled = total_throttled.saturating_add(state.throttled_count);
            total_dropped = total_dropped.saturating_add(state.dropped_count);
        }

        BridgeSummary {
            total_endpoints: self.endpoints.len(),
            connected_endpoints,
            degraded_endpoints,
            reconnecting_endpoints,
            suspended_endpoints,
            total_tx_packets,
            total_tx_bytes,
            total_throttled,
            total_dropped,
        }
    }
}

#[cfg(test)]
mod tests;
