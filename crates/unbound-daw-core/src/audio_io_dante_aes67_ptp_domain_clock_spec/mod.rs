use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;
const MAX_PTP_DOMAIN_STANDARD: u8 = 127;
const MAX_AUDIT_LOG_ENTRIES: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub enum PtpDomainClockError {
    InvalidDomainNumber {
        domain: u8,
        profile: String,
    },
    InvalidClockIdentity(String),
    InvalidSampleRate(u32),
    InvalidIntervalLog {
        field: String,
        value: i8,
        min: i8,
        max: i8,
    },
    InvalidNumericParameter {
        field: String,
        detail: String,
    },
    DuplicateNodeId(String),
    NodeNotFound(String),
    NoActiveGrandmaster,
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    ProfileInteropConflict {
        detail: String,
    },
    StreamNotFound(String),
    DuplicateStreamId(String),
    InsufficientDelaySamples {
        required: usize,
        actual: usize,
    },
    HoldoverBudgetExceeded {
        elapsed_ms: u64,
        limit_ms: u64,
    },
    DriftOutOfBounds {
        drift_ppm: f64,
        limit_ppm: f64,
    },
    InvariantViolation(String),
}

impl PtpDomainClockError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidDomainNumber { domain, profile } => {
                format!("时钟域编号 {domain} 超出配置档案「{profile}」允许范围")
            }
            Self::InvalidClockIdentity(raw) => {
                format!("无效的 IEEE 1588 时钟标识（须为 8 字节十六进制）：{raw}")
            }
            Self::InvalidSampleRate(rate) => {
                format!("不支持的音频采样率：{rate} Hz（仅支持标准音频时钟族）")
            }
            Self::InvalidIntervalLog {
                field,
                value,
                min,
                max,
            } => {
                format!("报文对数间隔参数「{field}」取值 {value} 越界，合法区间为 [{min}, {max}]")
            }
            Self::InvalidNumericParameter { field, detail } => {
                format!("数值参数「{field}」无效：{detail}")
            }
            Self::DuplicateNodeId(id) => format!("PTP 时钟节点标识重复：{id}"),
            Self::NodeNotFound(id) => format!("未找到指定的 PTP 时钟节点：{id}"),
            Self::NoActiveGrandmaster => {
                "当前域内无可用主时钟候选节点（所有节点离线或仅从模式）".to_string()
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                format!("时间戳非单调递增：上一次为 {previous_ns} ns，当前为 {current_ns} ns")
            }
            Self::ProfileInteropConflict { detail } => {
                format!("Dante 与 AES67 时钟档案互通冲突：{detail}")
            }
            Self::StreamNotFound(id) => format!("未找到指定的媒体音频流：{id}"),
            Self::DuplicateStreamId(id) => format!("媒体音频流标识重复：{id}"),
            Self::InsufficientDelaySamples { required, actual } => {
                format!("路径延迟样本不足：至少需要 {required} 条，当前仅有 {actual} 条")
            }
            Self::HoldoverBudgetExceeded {
                elapsed_ms,
                limit_ms,
            } => {
                format!("保持模式超时：已持续 {elapsed_ms} ms，超过上限 {limit_ms} ms")
            }
            Self::DriftOutOfBounds {
                drift_ppm,
                limit_ppm,
            } => {
                format!("时钟漂移率 {drift_ppm:.3} ppm 超出允许拉偏上限 ±{limit_ppm:.3} ppm")
            }
            Self::InvariantViolation(detail) => format!("时钟域不变量校验失败：{detail}"),
        }
    }
}

impl fmt::Display for PtpDomainClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for PtpDomainClockError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtpVersion {
    V1Ieee1588_2002,
    V2Ieee1588_2008,
    V21Ieee1588_2019,
}

impl PtpVersion {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::V1Ieee1588_2002 => "PTPv1 (IEEE 1588-2002)",
            Self::V2Ieee1588_2008 => "PTPv2 (IEEE 1588-2008)",
            Self::V21Ieee1588_2019 => "PTPv2.1 (IEEE 1588-2019)",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::V1Ieee1588_2002 => 1,
            Self::V2Ieee1588_2008 => 2,
            Self::V21Ieee1588_2019 => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioNetworkProfile {
    DanteNativeV1,
    DanteDomainV2,
    Aes67Media,
    SmpteSt2059,
    DanteAes67Bridge,
}

impl AudioNetworkProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DanteNativeV1 => "Dante 原生 PTPv1",
            Self::DanteDomainV2 => "Dante 域管理 PTPv2",
            Self::Aes67Media => "AES67 媒体时钟档案",
            Self::SmpteSt2059 => "SMPTE ST 2059-2 广播档案",
            Self::DanteAes67Bridge => "Dante/AES67 边界互通档案",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::DanteNativeV1 => 1,
            Self::DanteDomainV2 => 2,
            Self::Aes67Media => 3,
            Self::SmpteSt2059 => 4,
            Self::DanteAes67Bridge => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayMechanism {
    EndToEnd,
    PeerToPeer,
}

impl DelayMechanism {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EndToEnd => "端到端延迟测量 (E2E)",
            Self::PeerToPeer => "点对点延迟测量 (P2P)",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::EndToEnd => 1,
            Self::PeerToPeer => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportMode {
    UdpIpv4Multicast,
    UdpIpv4Unicast,
    Layer2Ethernet,
}

impl TransportMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UdpIpv4Multicast => "UDP/IPv4 组播",
            Self::UdpIpv4Unicast => "UDP/IPv4 单播",
            Self::Layer2Ethernet => "二层以太网帧",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::UdpIpv4Multicast => 1,
            Self::UdpIpv4Unicast => 2,
            Self::Layer2Ethernet => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DscpMarking {
    Cs7_56,
    Cs6_48,
    Ef46,
    Af41_34,
    Cs4_32,
    BestEffort0,
}

impl DscpMarking {
    pub fn dscp_value(self) -> u8 {
        match self {
            Self::Cs7_56 => 56,
            Self::Cs6_48 => 48,
            Self::Ef46 => 46,
            Self::Af41_34 => 34,
            Self::Cs4_32 => 32,
            Self::BestEffort0 => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Cs7_56 => "CS7 (56)",
            Self::Cs6_48 => "CS6 (48)",
            Self::Ef46 => "EF (46)",
            Self::Af41_34 => "AF41 (34)",
            Self::Cs4_32 => "CS4 (32)",
            Self::BestEffort0 => "尽力转发 (0)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockIdentity {
    bytes: [u8; 8],
}

impl ClockIdentity {
    pub fn from_bytes(bytes: [u8; 8]) -> Result<Self, PtpDomainClockError> {
        if bytes == [0u8; 8] || bytes == [0xffu8; 8] {
            return Err(PtpDomainClockError::InvalidClockIdentity(
                "禁止使用全零或全 FF 保留时钟标识".to_string(),
            ));
        }
        Ok(Self { bytes })
    }

    pub fn from_hex(input: &str) -> Result<Self, PtpDomainClockError> {
        let mut nibbles = Vec::with_capacity(16);
        for ch in input.chars() {
            if ch == ':' || ch == '-' || ch == ' ' {
                continue;
            }
            let val = match ch {
                '0'..='9' => (ch as u8) - b'0',
                'a'..='f' => (ch as u8) - b'a' + 10,
                'A'..='F' => (ch as u8) - b'A' + 10,
                _ => {
                    return Err(PtpDomainClockError::InvalidClockIdentity(input.to_string()));
                }
            };
            nibbles.push(val);
        }
        if nibbles.len() != 16 {
            return Err(PtpDomainClockError::InvalidClockIdentity(input.to_string()));
        }
        let mut bytes = [0u8; 8];
        for i in 0..8 {
            bytes[i] = (nibbles[i * 2] << 4) | nibbles[i * 2 + 1];
        }
        Self::from_bytes(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 8] {
        &self.bytes
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(23);
        for (idx, b) in self.bytes.iter().enumerate() {
            if idx > 0 {
                out.push(':');
            }
            let hi = b >> 4;
            let lo = b & 0x0f;
            out.push(hex_nibble(hi));
            out.push(hex_nibble(lo));
        }
        out
    }
}

fn hex_nibble(v: u8) -> char {
    match v {
        0..=9 => (b'0' + v) as char,
        10..=15 => (b'a' + (v - 10)) as char,
        _ => '0',
    }
}

pub fn is_supported_audio_sample_rate(sample_rate_hz: u32) -> bool {
    matches!(
        sample_rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtpDomainConfig {
    pub domain_number: u8,
    pub version: PtpVersion,
    pub profile: AudioNetworkProfile,
    pub delay_mechanism: DelayMechanism,
    pub transport: TransportMode,
    pub log_announce_interval: i8,
    pub announce_receipt_timeout: u8,
    pub log_sync_interval: i8,
    pub log_min_delay_req_interval: i8,
    pub ptp_dscp: DscpMarking,
    pub media_dscp: DscpMarking,
    pub sample_rate_hz: u32,
    pub media_clock_offset_ns: i64,
}

impl PtpDomainConfig {
    pub fn aes67_default(sample_rate_hz: u32) -> Result<Self, PtpDomainClockError> {
        let cfg = Self {
            domain_number: 0,
            version: PtpVersion::V2Ieee1588_2008,
            profile: AudioNetworkProfile::Aes67Media,
            delay_mechanism: DelayMechanism::EndToEnd,
            transport: TransportMode::UdpIpv4Multicast,
            log_announce_interval: 1,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            log_min_delay_req_interval: -3,
            ptp_dscp: DscpMarking::Ef46,
            media_dscp: DscpMarking::Af41_34,
            sample_rate_hz,
            media_clock_offset_ns: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn dante_native_default(sample_rate_hz: u32) -> Result<Self, PtpDomainClockError> {
        let cfg = Self {
            domain_number: 0,
            version: PtpVersion::V1Ieee1588_2002,
            profile: AudioNetworkProfile::DanteNativeV1,
            delay_mechanism: DelayMechanism::EndToEnd,
            transport: TransportMode::UdpIpv4Multicast,
            log_announce_interval: 0,
            announce_receipt_timeout: 3,
            log_sync_interval: -2,
            log_min_delay_req_interval: -2,
            ptp_dscp: DscpMarking::Cs7_56,
            media_dscp: DscpMarking::Ef46,
            sample_rate_hz,
            media_clock_offset_ns: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn dante_aes67_interop_default(sample_rate_hz: u32) -> Result<Self, PtpDomainClockError> {
        let cfg = Self {
            domain_number: 0,
            version: PtpVersion::V2Ieee1588_2008,
            profile: AudioNetworkProfile::DanteAes67Bridge,
            delay_mechanism: DelayMechanism::EndToEnd,
            transport: TransportMode::UdpIpv4Multicast,
            log_announce_interval: 0,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            log_min_delay_req_interval: -3,
            ptp_dscp: DscpMarking::Cs6_48,
            media_dscp: DscpMarking::Ef46,
            sample_rate_hz,
            media_clock_offset_ns: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn smpte_2059_default(sample_rate_hz: u32) -> Result<Self, PtpDomainClockError> {
        let cfg = Self {
            domain_number: 127,
            version: PtpVersion::V2Ieee1588_2008,
            profile: AudioNetworkProfile::SmpteSt2059,
            delay_mechanism: DelayMechanism::EndToEnd,
            transport: TransportMode::UdpIpv4Multicast,
            log_announce_interval: -2,
            announce_receipt_timeout: 3,
            log_sync_interval: -3,
            log_min_delay_req_interval: -3,
            ptp_dscp: DscpMarking::Ef46,
            media_dscp: DscpMarking::Af41_34,
            sample_rate_hz,
            media_clock_offset_ns: 0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PtpDomainClockError> {
        if !is_supported_audio_sample_rate(self.sample_rate_hz) {
            return Err(PtpDomainClockError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.domain_number > MAX_PTP_DOMAIN_STANDARD {
            return Err(PtpDomainClockError::InvalidDomainNumber {
                domain: self.domain_number,
                profile: self.profile.label_zh().to_string(),
            });
        }
        match self.profile {
            AudioNetworkProfile::DanteNativeV1 => {
                if self.version != PtpVersion::V1Ieee1588_2002 {
                    return Err(PtpDomainClockError::ProfileInteropConflict {
                        detail: "Dante 原生 PTPv1 档案必须使用 IEEE 1588-2002 版本".to_string(),
                    });
                }
                if self.domain_number != 0 {
                    return Err(PtpDomainClockError::InvalidDomainNumber {
                        domain: self.domain_number,
                        profile: self.profile.label_zh().to_string(),
                    });
                }
            }
            AudioNetworkProfile::Aes67Media => {
                if self.version == PtpVersion::V1Ieee1588_2002 {
                    return Err(PtpDomainClockError::ProfileInteropConflict {
                        detail: "AES67 档案不支持 PTPv1，必须使用 PTPv2 或 PTPv2.1".to_string(),
                    });
                }
                if self.delay_mechanism != DelayMechanism::EndToEnd {
                    return Err(PtpDomainClockError::ProfileInteropConflict {
                        detail: "AES67 标准要求使用端到端延迟测量 (E2E)".to_string(),
                    });
                }
                if self.log_announce_interval < -3 || self.log_announce_interval > 1 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_announce_interval".to_string(),
                        value: self.log_announce_interval,
                        min: -3,
                        max: 1,
                    });
                }
                if self.log_sync_interval < -4 || self.log_sync_interval > -1 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_sync_interval".to_string(),
                        value: self.log_sync_interval,
                        min: -4,
                        max: -1,
                    });
                }
                if self.log_min_delay_req_interval < -4 || self.log_min_delay_req_interval > 0 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_min_delay_req_interval".to_string(),
                        value: self.log_min_delay_req_interval,
                        min: -4,
                        max: 0,
                    });
                }
            }
            AudioNetworkProfile::DanteDomainV2
            | AudioNetworkProfile::SmpteSt2059
            | AudioNetworkProfile::DanteAes67Bridge => {
                if self.version == PtpVersion::V1Ieee1588_2002 {
                    return Err(PtpDomainClockError::ProfileInteropConflict {
                        detail: format!(
                            "档案「{}」要求使用 PTPv2 或 PTPv2.1 协议",
                            self.profile.label_zh()
                        ),
                    });
                }
                if self.log_announce_interval < -3 || self.log_announce_interval > 4 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_announce_interval".to_string(),
                        value: self.log_announce_interval,
                        min: -3,
                        max: 4,
                    });
                }
                if self.log_sync_interval < -7 || self.log_sync_interval > 1 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_sync_interval".to_string(),
                        value: self.log_sync_interval,
                        min: -7,
                        max: 1,
                    });
                }
                if self.log_min_delay_req_interval < -7 || self.log_min_delay_req_interval > 4 {
                    return Err(PtpDomainClockError::InvalidIntervalLog {
                        field: "log_min_delay_req_interval".to_string(),
                        value: self.log_min_delay_req_interval,
                        min: -7,
                        max: 4,
                    });
                }
            }
        }
        if self.announce_receipt_timeout < 2 || self.announce_receipt_timeout > 10 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "announce_receipt_timeout".to_string(),
                detail: "通告超时倍数须在 2 至 10 之间".to_string(),
            });
        }
        Ok(())
    }

    pub fn announce_interval_ms(&self) -> f64 {
        pow2_log_interval_ms(self.log_announce_interval)
    }

    pub fn sync_interval_ms(&self) -> f64 {
        pow2_log_interval_ms(self.log_sync_interval)
    }

    pub fn delay_req_interval_ms(&self) -> f64 {
        pow2_log_interval_ms(self.log_min_delay_req_interval)
    }

    pub fn announce_timeout_ms(&self) -> f64 {
        self.announce_interval_ms() * (self.announce_receipt_timeout as f64)
    }

    pub fn check_interop_with(&self, peer: &Self) -> Result<Vec<String>, PtpDomainClockError> {
        self.validate()?;
        peer.validate()?;
        if self.domain_number != peer.domain_number {
            return Err(PtpDomainClockError::ProfileInteropConflict {
                detail: format!(
                    "域编号不一致（本端 {} vs 对端 {}），无法直接锁定同一主时钟",
                    self.domain_number, peer.domain_number
                ),
            });
        }
        if self.version != peer.version
            && self.profile != AudioNetworkProfile::DanteAes67Bridge
            && peer.profile != AudioNetworkProfile::DanteAes67Bridge
        {
            return Err(PtpDomainClockError::ProfileInteropConflict {
                detail: format!(
                    "PTP 协议版本不兼容（本端 {} vs 对端 {}），需部署 Dante/AES67 边界时钟桥接",
                    self.version.label_zh(),
                    peer.version.label_zh()
                ),
            });
        }
        if self.delay_mechanism != peer.delay_mechanism {
            return Err(PtpDomainClockError::ProfileInteropConflict {
                detail: format!(
                    "延迟测量机制不一致（本端 {} vs 对端 {}）",
                    self.delay_mechanism.label_zh(),
                    peer.delay_mechanism.label_zh()
                ),
            });
        }
        let mut advisories = Vec::new();
        if self.sample_rate_hz != peer.sample_rate_hz {
            advisories.push(format!(
                "采样率不同（本端 {} Hz vs 对端 {} Hz），媒体流跨节点传输需启用采样率转换",
                self.sample_rate_hz, peer.sample_rate_hz
            ));
        }
        if self.ptp_dscp != peer.ptp_dscp {
            advisories.push(format!(
                "PTP 报文 DSCP 标记不一致（本端 {} vs 对端 {}），请核对交换机 QoS 队列映射",
                self.ptp_dscp.label_zh(),
                peer.ptp_dscp.label_zh()
            ));
        }
        if (self.log_sync_interval - peer.log_sync_interval).abs() > 2 {
            advisories.push(format!(
                "Sync 报文速率差异较大（本端 log2={} vs 对端 log2={}），可能增大伺服抖动",
                self.log_sync_interval, peer.log_sync_interval
            ));
        }
        Ok(advisories)
    }
}

fn pow2_log_interval_ms(log_val: i8) -> f64 {
    1000.0 * 2.0_f64.powi(log_val as i32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockQuality {
    pub clock_class: u8,
    pub clock_accuracy: u8,
    pub offset_scaled_log_variance: u16,
}

impl ClockQuality {
    pub fn gps_locked() -> Self {
        Self {
            clock_class: 6,
            clock_accuracy: 0x21,
            offset_scaled_log_variance: 0x436a,
        }
    }

    pub fn holdover_in_spec() -> Self {
        Self {
            clock_class: 7,
            clock_accuracy: 0x23,
            offset_scaled_log_variance: 0x4e5d,
        }
    }

    pub fn default_ordinary() -> Self {
        Self {
            clock_class: 248,
            clock_accuracy: 0xfe,
            offset_scaled_log_variance: 0xffff,
        }
    }

    pub fn slave_only() -> Self {
        Self {
            clock_class: 255,
            clock_accuracy: 0xfe,
            offset_scaled_log_variance: 0xffff,
        }
    }

    pub fn is_slave_only(&self) -> bool {
        self.clock_class == 255
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeSource {
    AtomicClock,
    Gps,
    TerrestrialRadio,
    Ptp,
    Ntp,
    HandSet,
    Other,
    InternalOscillator,
}

impl TimeSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AtomicClock => "原子钟",
            Self::Gps => "卫星导航授时 (GPS/GNSS)",
            Self::TerrestrialRadio => "地面无线电授时",
            Self::Ptp => "上级 PTP 域",
            Self::Ntp => "网络时间协议 (NTP)",
            Self::HandSet => "人工校时",
            Self::Other => "其他外部基准",
            Self::InternalOscillator => "本地晶体振荡器",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::AtomicClock => 0x10,
            Self::Gps => 0x20,
            Self::TerrestrialRadio => 0x30,
            Self::Ptp => 0x40,
            Self::Ntp => 0x50,
            Self::HandSet => 0x60,
            Self::Other => 0x90,
            Self::InternalOscillator => 0xa0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PtpPortRole {
    Grandmaster,
    Slave,
    Passive,
    Listening,
    Faulty,
    Disabled,
}

impl PtpPortRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Grandmaster => "主时钟 (Grandmaster)",
            Self::Slave => "从时钟 (Slave)",
            Self::Passive => "热备被动 (Passive)",
            Self::Listening => "监听中 (Listening)",
            Self::Faulty => "故障隔离 (Faulty)",
            Self::Disabled => "已禁用 (Disabled)",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PtpClockNode {
    pub node_id: String,
    pub clock_identity: ClockIdentity,
    pub domain_number: u8,
    pub profile: AudioNetworkProfile,
    pub priority1: u8,
    pub quality: ClockQuality,
    pub priority2: u8,
    pub steps_removed: u16,
    pub time_source: TimeSource,
    pub preferred_leader: bool,
    pub external_word_clock_synced: bool,
    pub slave_only: bool,
    pub online: bool,
}

impl PtpClockNode {
    pub fn validate(&self) -> Result<(), PtpDomainClockError> {
        if self.node_id.trim().is_empty() {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "node_id".to_string(),
                detail: "节点标识不能为空".to_string(),
            });
        }
        if self.domain_number > MAX_PTP_DOMAIN_STANDARD {
            return Err(PtpDomainClockError::InvalidDomainNumber {
                domain: self.domain_number,
                profile: self.profile.label_zh().to_string(),
            });
        }
        Ok(())
    }

    pub fn can_be_grandmaster(&self) -> bool {
        self.online && !self.slave_only && !self.quality.is_slave_only()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BmcaComparisonReason {
    SingleCandidate,
    DantePreferredLeader,
    DanteExternalWordClock,
    Priority1,
    ClockClass,
    ClockAccuracy,
    ScaledLogVariance,
    Priority2,
    ClockIdentity,
    StepsRemoved,
}

impl BmcaComparisonReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SingleCandidate => "唯一在线主时钟候选节点",
            Self::DantePreferredLeader => "Dante 优先主时钟标志胜出",
            Self::DanteExternalWordClock => "Dante 外部字时钟同步标志胜出",
            Self::Priority1 => "BMCA Priority1 更小者胜出",
            Self::ClockClass => "BMCA ClockClass 等级更优者胜出",
            Self::ClockAccuracy => "BMCA ClockAccuracy 精度更高者胜出",
            Self::ScaledLogVariance => "BMCA 稳定度方差更低者胜出",
            Self::Priority2 => "BMCA Priority2 更小者胜出",
            Self::ClockIdentity => "BMCA ClockIdentity 字典序更小者胜出",
            Self::StepsRemoved => "BMCA 跳数 StepsRemoved 更少者胜出",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BmcaElectionResult {
    pub grandmaster_id: String,
    pub grandmaster_identity: ClockIdentity,
    pub deciding_factor: BmcaComparisonReason,
    pub port_roles: BTreeMap<String, PtpPortRole>,
    pub failover_order: Vec<String>,
    pub warnings_zh: Vec<String>,
}

pub fn compare_bmca_candidates(
    a: &PtpClockNode,
    b: &PtpClockNode,
    profile: AudioNetworkProfile,
) -> (std::cmp::Ordering, BmcaComparisonReason) {
    if profile == AudioNetworkProfile::DanteNativeV1 {
        if a.preferred_leader != b.preferred_leader {
            let ord = if a.preferred_leader {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
            return (ord, BmcaComparisonReason::DantePreferredLeader);
        }
        if a.external_word_clock_synced != b.external_word_clock_synced {
            let ord = if a.external_word_clock_synced {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
            return (ord, BmcaComparisonReason::DanteExternalWordClock);
        }
    }
    if a.priority1 != b.priority1 {
        return (
            a.priority1.cmp(&b.priority1),
            BmcaComparisonReason::Priority1,
        );
    }
    if a.quality.clock_class != b.quality.clock_class {
        return (
            a.quality.clock_class.cmp(&b.quality.clock_class),
            BmcaComparisonReason::ClockClass,
        );
    }
    if a.quality.clock_accuracy != b.quality.clock_accuracy {
        return (
            a.quality.clock_accuracy.cmp(&b.quality.clock_accuracy),
            BmcaComparisonReason::ClockAccuracy,
        );
    }
    if a.quality.offset_scaled_log_variance != b.quality.offset_scaled_log_variance {
        return (
            a.quality
                .offset_scaled_log_variance
                .cmp(&b.quality.offset_scaled_log_variance),
            BmcaComparisonReason::ScaledLogVariance,
        );
    }
    if a.priority2 != b.priority2 {
        return (
            a.priority2.cmp(&b.priority2),
            BmcaComparisonReason::Priority2,
        );
    }
    if a.clock_identity != b.clock_identity {
        return (
            a.clock_identity.cmp(&b.clock_identity),
            BmcaComparisonReason::ClockIdentity,
        );
    }
    (
        a.steps_removed.cmp(&b.steps_removed),
        BmcaComparisonReason::StepsRemoved,
    )
}

pub fn elect_domain_grandmaster(
    domain_config: &PtpDomainConfig,
    nodes: &BTreeMap<String, PtpClockNode>,
) -> Result<BmcaElectionResult, PtpDomainClockError> {
    domain_config.validate()?;
    let mut candidates: Vec<&PtpClockNode> = Vec::new();
    let mut warnings_zh = Vec::new();
    let mut port_roles = BTreeMap::new();

    for (id, node) in nodes {
        node.validate()?;
        if !node.online {
            port_roles.insert(id.clone(), PtpPortRole::Disabled);
            continue;
        }
        if node.domain_number != domain_config.domain_number {
            port_roles.insert(id.clone(), PtpPortRole::Faulty);
            warnings_zh.push(format!(
                "节点「{id}」域编号 {} 与本域 {} 不匹配，已标记为故障隔离",
                node.domain_number, domain_config.domain_number
            ));
            continue;
        }
        if node.can_be_grandmaster() {
            candidates.push(node);
        } else {
            port_roles.insert(id.clone(), PtpPortRole::Slave);
        }
    }

    if candidates.is_empty() {
        return Err(PtpDomainClockError::NoActiveGrandmaster);
    }

    candidates.sort_by(|a, b| compare_bmca_candidates(a, b, domain_config.profile).0);

    let winner = candidates[0];
    let deciding_factor = if candidates.len() == 1 {
        BmcaComparisonReason::SingleCandidate
    } else {
        compare_bmca_candidates(winner, candidates[1], domain_config.profile).1
    };

    port_roles.insert(winner.node_id.clone(), PtpPortRole::Grandmaster);
    let mut failover_order = Vec::with_capacity(candidates.len());
    for (idx, node) in candidates.iter().enumerate() {
        failover_order.push(node.node_id.clone());
        if idx == 1 {
            port_roles.insert(node.node_id.clone(), PtpPortRole::Passive);
        } else if idx > 1 {
            port_roles.insert(node.node_id.clone(), PtpPortRole::Slave);
        }
    }

    let preferred_count = candidates.iter().filter(|n| n.preferred_leader).count();
    if domain_config.profile == AudioNetworkProfile::DanteNativeV1 && preferred_count > 1 {
        warnings_zh.push(format!(
            "检测到 {preferred_count} 个节点同时启用 Dante 优先主时钟，建议仅保留单一优先主节点"
        ));
    }

    Ok(BmcaElectionResult {
        grandmaster_id: winner.node_id.clone(),
        grandmaster_identity: winner.clock_identity,
        deciding_factor,
        port_roles,
        failover_order,
        warnings_zh,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PtpDelaySample {
    pub seq_id: u32,
    pub t1_master_tx_ns: u64,
    pub t2_slave_rx_ns: u64,
    pub t3_slave_tx_ns: u64,
    pub t4_master_rx_ns: u64,
    pub correction_sync_ns: i64,
    pub correction_delay_resp_ns: i64,
    pub asymmetry_compensation_ns: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayMeasurement {
    pub seq_id: u32,
    pub master_to_slave_ns: i64,
    pub slave_to_master_ns: i64,
    pub mean_path_delay_ns: i64,
    pub offset_from_master_ns: i64,
}

impl PtpDelaySample {
    pub fn evaluate(&self) -> Result<DelayMeasurement, PtpDomainClockError> {
        let t1 = i128::from(self.t1_master_tx_ns);
        let t2 = i128::from(self.t2_slave_rx_ns);
        let t3 = i128::from(self.t3_slave_tx_ns);
        let t4 = i128::from(self.t4_master_rx_ns);
        let c_sync = i128::from(self.correction_sync_ns);
        let c_delay = i128::from(self.correction_delay_resp_ns);
        let asym = i128::from(self.asymmetry_compensation_ns);

        if t3 < t2 {
            return Err(PtpDomainClockError::NonMonotonicTimestamp {
                previous_ns: self.t2_slave_rx_ns,
                current_ns: self.t3_slave_tx_ns,
            });
        }

        let m2s = (t2 - t1) - c_sync;
        let s2m = (t4 - t3) - c_delay;
        let mean_delay = (m2s + s2m) / 2;
        if mean_delay < 0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "mean_path_delay_ns".to_string(),
                detail: format!("计算得到负路径延迟 {mean_delay} ns，时间戳或修正域异常"),
            });
        }
        let offset = (m2s - s2m) / 2 - asym;

        let master_to_slave_ns =
            i64::try_from(m2s).map_err(|_| PtpDomainClockError::InvalidNumericParameter {
                field: "master_to_slave_ns".to_string(),
                detail: "主到从时间差超出 i64 范围".to_string(),
            })?;
        let slave_to_master_ns =
            i64::try_from(s2m).map_err(|_| PtpDomainClockError::InvalidNumericParameter {
                field: "slave_to_master_ns".to_string(),
                detail: "从到主时间差超出 i64 范围".to_string(),
            })?;
        let mean_path_delay_ns = i64::try_from(mean_delay).map_err(|_| {
            PtpDomainClockError::InvalidNumericParameter {
                field: "mean_path_delay_ns".to_string(),
                detail: "平均路径延迟超出 i64 范围".to_string(),
            }
        })?;
        let offset_from_master_ns =
            i64::try_from(offset).map_err(|_| PtpDomainClockError::InvalidNumericParameter {
                field: "offset_from_master_ns".to_string(),
                detail: "主从时钟偏移超出 i64 范围".to_string(),
            })?;

        Ok(DelayMeasurement {
            seq_id: self.seq_id,
            master_to_slave_ns,
            slave_to_master_ns,
            mean_path_delay_ns,
            offset_from_master_ns,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayFilterStats {
    pub sample_count: usize,
    pub rejected_outliers: u64,
    pub min_path_delay_ns: i64,
    pub median_path_delay_ns: i64,
    pub p95_path_delay_ns: i64,
    pub max_path_delay_ns: i64,
    pub pdv_ns: f64,
    pub smoothed_path_delay_ns: f64,
    pub smoothed_offset_ns: f64,
    pub offset_jitter_rms_ns: f64,
}

#[derive(Clone, Debug)]
pub struct PtpOffsetEstimator {
    window_capacity: usize,
    ewma_alpha: f64,
    outlier_pdv_threshold_ns: i64,
    history: VecDeque<DelayMeasurement>,
    smoothed_delay_ns: Option<f64>,
    smoothed_offset_ns: Option<f64>,
    rejected_outliers: u64,
}

impl PtpOffsetEstimator {
    pub fn new(
        window_capacity: usize,
        ewma_alpha: f64,
        outlier_pdv_threshold_ns: i64,
    ) -> Result<Self, PtpDomainClockError> {
        if window_capacity < 4 || window_capacity > 2048 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "window_capacity".to_string(),
                detail: "延迟滤波窗口长度须在 4 至 2048 之间".to_string(),
            });
        }
        if !ewma_alpha.is_finite() || ewma_alpha <= 0.0 || ewma_alpha > 1.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "ewma_alpha".to_string(),
                detail: "指数平滑系数须位于 (0.0, 1.0] 区间".to_string(),
            });
        }
        if outlier_pdv_threshold_ns <= 0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "outlier_pdv_threshold_ns".to_string(),
                detail: "离群包延迟抖动阈值必须大于 0 ns".to_string(),
            });
        }
        Ok(Self {
            window_capacity,
            ewma_alpha,
            outlier_pdv_threshold_ns,
            history: VecDeque::with_capacity(window_capacity),
            smoothed_delay_ns: None,
            smoothed_offset_ns: None,
            rejected_outliers: 0,
        })
    }

    pub fn push_sample(
        &mut self,
        sample: &PtpDelaySample,
    ) -> Result<(DelayMeasurement, bool), PtpDomainClockError> {
        let meas = sample.evaluate()?;
        let is_outlier = if self.history.len() >= 4 {
            let min_delay = match self.history.iter().map(|m| m.mean_path_delay_ns).min() {
                Some(v) => v,
                None => meas.mean_path_delay_ns,
            };
            meas.mean_path_delay_ns.saturating_sub(min_delay) > self.outlier_pdv_threshold_ns
        } else {
            false
        };

        if is_outlier {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            return Ok((meas, true));
        }

        if self.history.len() == self.window_capacity {
            let _ = self.history.pop_front();
        }
        self.history.push_back(meas);

        let d = meas.mean_path_delay_ns as f64;
        let o = meas.offset_from_master_ns as f64;
        let next_d = match self.smoothed_delay_ns {
            Some(prev) => prev * (1.0 - self.ewma_alpha) + d * self.ewma_alpha,
            None => d,
        };
        let next_o = match self.smoothed_offset_ns {
            Some(prev) => prev * (1.0 - self.ewma_alpha) + o * self.ewma_alpha,
            None => o,
        };
        self.smoothed_delay_ns = Some(next_d);
        self.smoothed_offset_ns = Some(next_o);
        Ok((meas, false))
    }

    pub fn stats(&self) -> Result<DelayFilterStats, PtpDomainClockError> {
        if self.history.is_empty() {
            return Err(PtpDomainClockError::InsufficientDelaySamples {
                required: 1,
                actual: 0,
            });
        }
        let mut delays: Vec<i64> = self.history.iter().map(|m| m.mean_path_delay_ns).collect();
        delays.sort_unstable();
        let n = delays.len();
        let min_d = delays[0];
        let max_d = delays[n - 1];
        let median_d = if n % 2 == 1 {
            delays[n / 2]
        } else {
            (delays[n / 2 - 1] + delays[n / 2]) / 2
        };
        let p95_idx = ((n - 1) * 95) / 100;
        let p95_d = delays[p95_idx];
        let pdv_ns = (p95_d - min_d) as f64;

        let mean_off = self
            .history
            .iter()
            .map(|m| m.offset_from_master_ns as f64)
            .sum::<f64>()
            / (n as f64);
        let var_off = self
            .history
            .iter()
            .map(|m| {
                let diff = (m.offset_from_master_ns as f64) - mean_off;
                diff * diff
            })
            .sum::<f64>()
            / (n as f64);

        Ok(DelayFilterStats {
            sample_count: n,
            rejected_outliers: self.rejected_outliers,
            min_path_delay_ns: min_d,
            median_path_delay_ns: median_d,
            p95_path_delay_ns: p95_d,
            max_path_delay_ns: max_d,
            pdv_ns,
            smoothed_path_delay_ns: match self.smoothed_delay_ns {
                Some(v) => v,
                None => median_d as f64,
            },
            smoothed_offset_ns: match self.smoothed_offset_ns {
                Some(v) => v,
                None => mean_off,
            },
            offset_jitter_rms_ns: var_off.sqrt(),
        })
    }

    pub fn reset(&mut self) {
        self.history.clear();
        self.smoothed_delay_ns = None;
        self.smoothed_offset_ns = None;
        self.rejected_outliers = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockLockState {
    Unlocked,
    Acquiring,
    PhaseConverging,
    Locked,
    Holdover,
    Faulted,
}

impl ClockLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定 (Unlocked)",
            Self::Acquiring => "捕获主时钟 (Acquiring)",
            Self::PhaseConverging => "相位收敛中 (PhaseConverging)",
            Self::Locked => "已锁定 (Locked)",
            Self::Holdover => "保持模式 (Holdover)",
            Self::Faulted => "时钟故障 (Faulted)",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Unlocked => 0,
            Self::Acquiring => 1,
            Self::PhaseConverging => 2,
            Self::Locked => 3,
            Self::Holdover => 4,
            Self::Faulted => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockServoConfig {
    pub kp_ppm_per_us: f64,
    pub ki_ppm_per_us_sec: f64,
    pub max_freq_adjust_ppm: f64,
    pub step_threshold_ns: i64,
    pub lock_offset_threshold_ns: i64,
    pub lock_jitter_threshold_ns: f64,
    pub lock_consecutive_samples: u32,
    pub unlock_offset_threshold_ns: i64,
    pub holdover_max_duration_ms: u64,
    pub holdover_drift_ppb_per_sec: f64,
    pub max_allowed_drift_ppm: f64,
}

impl ClockServoConfig {
    pub fn aes67_strict() -> Self {
        Self {
            kp_ppm_per_us: 0.70,
            ki_ppm_per_us_sec: 0.30,
            max_freq_adjust_ppm: 100.0,
            step_threshold_ns: 100_000,
            lock_offset_threshold_ns: 1_000,
            lock_jitter_threshold_ns: 500.0,
            lock_consecutive_samples: 8,
            unlock_offset_threshold_ns: 5_000,
            holdover_max_duration_ms: 30_000,
            holdover_drift_ppb_per_sec: 2.5,
            max_allowed_drift_ppm: 50.0,
        }
    }

    pub fn validate(&self) -> Result<(), PtpDomainClockError> {
        if !self.kp_ppm_per_us.is_finite() || self.kp_ppm_per_us <= 0.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "kp_ppm_per_us".to_string(),
                detail: "比例增益必须为正有限实数".to_string(),
            });
        }
        if !self.ki_ppm_per_us_sec.is_finite() || self.ki_ppm_per_us_sec < 0.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "ki_ppm_per_us_sec".to_string(),
                detail: "积分增益必须为非负有限实数".to_string(),
            });
        }
        if !self.max_freq_adjust_ppm.is_finite()
            || self.max_freq_adjust_ppm <= 0.0
            || self.max_freq_adjust_ppm > 500.0
        {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "max_freq_adjust_ppm".to_string(),
                detail: "最大频率微调范围须位于 (0, 500] ppm".to_string(),
            });
        }
        if self.step_threshold_ns <= 0 || self.lock_offset_threshold_ns <= 0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "lock_offset_threshold_ns".to_string(),
                detail: "步进阈值与锁定偏移阈值必须大于 0 ns".to_string(),
            });
        }
        if self.unlock_offset_threshold_ns <= self.lock_offset_threshold_ns {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "unlock_offset_threshold_ns".to_string(),
                detail: "失锁迟滞阈值必须严格大于锁定阈值".to_string(),
            });
        }
        if !self.lock_jitter_threshold_ns.is_finite() || self.lock_jitter_threshold_ns <= 0.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "lock_jitter_threshold_ns".to_string(),
                detail: "锁定抖动阈值必须为正有限实数".to_string(),
            });
        }
        if self.lock_consecutive_samples == 0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "lock_consecutive_samples".to_string(),
                detail: "连续稳定采样门槛必须大于 0".to_string(),
            });
        }
        if self.holdover_max_duration_ms == 0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "holdover_max_duration_ms".to_string(),
                detail: "保持模式最大时长必须大于 0 ms".to_string(),
            });
        }
        if !self.holdover_drift_ppb_per_sec.is_finite() || self.holdover_drift_ppb_per_sec < 0.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "holdover_drift_ppb_per_sec".to_string(),
                detail: "保持模式晶振漂移率必须为非负有限实数".to_string(),
            });
        }
        if !self.max_allowed_drift_ppm.is_finite()
            || self.max_allowed_drift_ppm <= 0.0
            || self.max_allowed_drift_ppm > self.max_freq_adjust_ppm
        {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "max_allowed_drift_ppm".to_string(),
                detail: "允许漂移上限须为正数且不超过最大频率微调范围".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServoTransitionRecord {
    pub timestamp_ns: u64,
    pub from: ClockLockState,
    pub to: ClockLockState,
    pub reason_zh: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ServoStepOutput {
    pub timestamp_ns: u64,
    pub offset_ns: i64,
    pub mean_path_delay_ns: i64,
    pub freq_adjust_ppm: f64,
    pub phase_step_applied_ns: i64,
    pub state: ClockLockState,
    pub estimated_media_clock_ratio: f64,
}

#[derive(Clone, Debug)]
pub struct PtpClockServo {
    config: ClockServoConfig,
    state: ClockLockState,
    integral_ppm: f64,
    last_freq_adjust_ppm: f64,
    last_timestamp_ns: Option<u64>,
    stable_streak: u32,
    holdover_elapsed_ms: u64,
    holdover_projected_phase_error_ns: f64,
    phase_steps_count: u64,
    transitions: Vec<ServoTransitionRecord>,
}

impl PtpClockServo {
    pub fn new(config: ClockServoConfig) -> Result<Self, PtpDomainClockError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ClockLockState::Unlocked,
            integral_ppm: 0.0,
            last_freq_adjust_ppm: 0.0,
            last_timestamp_ns: None,
            stable_streak: 0,
            holdover_elapsed_ms: 0,
            holdover_projected_phase_error_ns: 0.0,
            phase_steps_count: 0,
            transitions: Vec::new(),
        })
    }

    pub fn state(&self) -> ClockLockState {
        self.state
    }

    pub fn config(&self) -> &ClockServoConfig {
        &self.config
    }

    pub fn current_freq_adjust_ppm(&self) -> f64 {
        self.last_freq_adjust_ppm
    }

    pub fn holdover_elapsed_ms(&self) -> u64 {
        self.holdover_elapsed_ms
    }

    pub fn holdover_projected_phase_error_ns(&self) -> f64 {
        self.holdover_projected_phase_error_ns
    }

    pub fn phase_steps_count(&self) -> u64 {
        self.phase_steps_count
    }

    pub fn transitions(&self) -> &[ServoTransitionRecord] {
        &self.transitions
    }

    fn transition_to(&mut self, next: ClockLockState, timestamp_ns: u64, reason_zh: String) {
        if self.state != next {
            if self.transitions.len() >= MAX_AUDIT_LOG_ENTRIES {
                let _ = self.transitions.remove(0);
            }
            self.transitions.push(ServoTransitionRecord {
                timestamp_ns,
                from: self.state,
                to: next,
                reason_zh,
            });
            self.state = next;
        }
    }

    pub fn update(
        &mut self,
        timestamp_ns: u64,
        offset_ns: i64,
        mean_path_delay_ns: i64,
        jitter_rms_ns: f64,
    ) -> Result<ServoStepOutput, PtpDomainClockError> {
        if !jitter_rms_ns.is_finite() || jitter_rms_ns < 0.0 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "jitter_rms_ns".to_string(),
                detail: "抖动均方根值必须为非负有限实数".to_string(),
            });
        }
        let dt_sec = match self.last_timestamp_ns {
            Some(prev) => {
                if timestamp_ns <= prev {
                    return Err(PtpDomainClockError::NonMonotonicTimestamp {
                        previous_ns: prev,
                        current_ns: timestamp_ns,
                    });
                }
                ((timestamp_ns - prev) as f64) / 1_000_000_000.0
            }
            None => 0.125,
        };
        self.last_timestamp_ns = Some(timestamp_ns);
        self.holdover_elapsed_ms = 0;
        self.holdover_projected_phase_error_ns = 0.0;

        if self.state == ClockLockState::Unlocked || self.state == ClockLockState::Holdover {
            self.transition_to(
                ClockLockState::Acquiring,
                timestamp_ns,
                "接收到有效主时钟同步报文，进入捕获阶段".to_string(),
            );
        }

        let abs_offset = offset_ns.saturating_abs();
        let mut phase_step_applied_ns = 0i64;
        if abs_offset > self.config.step_threshold_ns && self.state != ClockLockState::Locked {
            phase_step_applied_ns = -offset_ns;
            self.phase_steps_count = self.phase_steps_count.saturating_add(1);
            self.stable_streak = 0;
            self.transition_to(
                ClockLockState::PhaseConverging,
                timestamp_ns,
                format!("偏移量 {offset_ns} ns 超过步进阈值，已执行粗相位步进校正"),
            );
            let output = ServoStepOutput {
                timestamp_ns,
                offset_ns: 0,
                mean_path_delay_ns,
                freq_adjust_ppm: self.last_freq_adjust_ppm,
                phase_step_applied_ns,
                state: self.state,
                estimated_media_clock_ratio: 1.0 + self.last_freq_adjust_ppm * 1.0e-6,
            };
            return Ok(output);
        }

        let offset_us = (offset_ns as f64) / 1_000.0;
        let proportional = -self.config.kp_ppm_per_us * offset_us;
        let tentative_integral =
            self.integral_ppm - self.config.ki_ppm_per_us_sec * offset_us * dt_sec;
        let clamped_integral = tentative_integral.clamp(
            -self.config.max_freq_adjust_ppm,
            self.config.max_freq_adjust_ppm,
        );
        self.integral_ppm = clamped_integral;
        let raw_adjust = proportional + self.integral_ppm;
        let freq_adjust_ppm = raw_adjust.clamp(
            -self.config.max_freq_adjust_ppm,
            self.config.max_freq_adjust_ppm,
        );
        self.last_freq_adjust_ppm = freq_adjust_ppm;

        if self.integral_ppm.abs() > self.config.max_allowed_drift_ppm {
            self.stable_streak = 0;
            self.transition_to(
                ClockLockState::Faulted,
                timestamp_ns,
                format!(
                    "积分漂移量 {:.3} ppm 超过上限 ±{:.3} ppm",
                    self.integral_ppm, self.config.max_allowed_drift_ppm
                ),
            );
            return Err(PtpDomainClockError::DriftOutOfBounds {
                drift_ppm: self.integral_ppm,
                limit_ppm: self.config.max_allowed_drift_ppm,
            });
        }

        match self.state {
            ClockLockState::Acquiring | ClockLockState::PhaseConverging => {
                if self.state == ClockLockState::Acquiring {
                    self.transition_to(
                        ClockLockState::PhaseConverging,
                        timestamp_ns,
                        "进入连续相位微调收敛阶段".to_string(),
                    );
                }
                if abs_offset <= self.config.lock_offset_threshold_ns
                    && jitter_rms_ns <= self.config.lock_jitter_threshold_ns
                {
                    self.stable_streak = self.stable_streak.saturating_add(1);
                    if self.stable_streak >= self.config.lock_consecutive_samples {
                        self.transition_to(
                            ClockLockState::Locked,
                            timestamp_ns,
                            format!(
                                "连续 {} 次采样满足偏移 <= {} ns 且抖动 <= {:.1} ns，锁定完成",
                                self.stable_streak,
                                self.config.lock_offset_threshold_ns,
                                self.config.lock_jitter_threshold_ns
                            ),
                        );
                    }
                } else {
                    self.stable_streak = 0;
                }
            }
            ClockLockState::Locked => {
                if abs_offset > self.config.unlock_offset_threshold_ns {
                    self.stable_streak = 0;
                    self.transition_to(
                        ClockLockState::PhaseConverging,
                        timestamp_ns,
                        format!(
                            "相位偏移 {offset_ns} ns 突破失锁迟滞阈值 {} ns，退回收敛状态",
                            self.config.unlock_offset_threshold_ns
                        ),
                    );
                }
            }
            ClockLockState::Faulted => {
                if abs_offset <= self.config.lock_offset_threshold_ns
                    && self.integral_ppm.abs() <= self.config.max_allowed_drift_ppm
                {
                    self.stable_streak = 1;
                    self.transition_to(
                        ClockLockState::PhaseConverging,
                        timestamp_ns,
                        "故障恢复：偏移与漂移回归正常区间".to_string(),
                    );
                }
            }
            ClockLockState::Unlocked | ClockLockState::Holdover => {}
        }

        Ok(ServoStepOutput {
            timestamp_ns,
            offset_ns,
            mean_path_delay_ns,
            freq_adjust_ppm,
            phase_step_applied_ns,
            state: self.state,
            estimated_media_clock_ratio: 1.0 + freq_adjust_ppm * 1.0e-6,
        })
    }

    pub fn advance_holdover(
        &mut self,
        delta_ms: u64,
        timestamp_ns: u64,
    ) -> Result<ClockLockState, PtpDomainClockError> {
        if let Some(prev) = self.last_timestamp_ns
            && timestamp_ns < prev
        {
            return Err(PtpDomainClockError::NonMonotonicTimestamp {
                previous_ns: prev,
                current_ns: timestamp_ns,
            });
        }
        self.last_timestamp_ns = Some(timestamp_ns);
        self.stable_streak = 0;
        if self.state == ClockLockState::Locked || self.state == ClockLockState::PhaseConverging {
            self.transition_to(
                ClockLockState::Holdover,
                timestamp_ns,
                "主时钟同步报文超时，切换至本地晶振保持模式".to_string(),
            );
        } else if self.state == ClockLockState::Unlocked || self.state == ClockLockState::Acquiring
        {
            self.transition_to(
                ClockLockState::Holdover,
                timestamp_ns,
                "未锁定状态下触发主时钟丢失，进入受限保持模式".to_string(),
            );
        }

        self.holdover_elapsed_ms = self.holdover_elapsed_ms.saturating_add(delta_ms);
        let t_sec = (self.holdover_elapsed_ms as f64) / 1_000.0;
        self.holdover_projected_phase_error_ns =
            0.5 * self.config.holdover_drift_ppb_per_sec * t_sec * t_sec;

        if self.holdover_elapsed_ms > self.config.holdover_max_duration_ms {
            self.transition_to(
                ClockLockState::Faulted,
                timestamp_ns,
                format!(
                    "保持模式持续 {} ms 超出预算 {} ms，进入故障状态",
                    self.holdover_elapsed_ms, self.config.holdover_max_duration_ms
                ),
            );
            return Err(PtpDomainClockError::HoldoverBudgetExceeded {
                elapsed_ms: self.holdover_elapsed_ms,
                limit_ms: self.config.holdover_max_duration_ms,
            });
        }
        Ok(self.state)
    }

    pub fn reset(&mut self) {
        self.state = ClockLockState::Unlocked;
        self.integral_ppm = 0.0;
        self.last_freq_adjust_ppm = 0.0;
        self.last_timestamp_ns = None;
        self.stable_streak = 0;
        self.holdover_elapsed_ms = 0;
        self.holdover_projected_phase_error_ns = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaClockSyncMode {
    HardwarePllLocked,
    SoftwareAsrcResample,
    SlipBufferFallback,
}

impl MediaClockSyncMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardwarePllLocked => "硬件锁相环直锁 (零重采样)",
            Self::SoftwareAsrcResample => "软件异步重采样补偿 (ASRC)",
            Self::SlipBufferFallback => "滑动缓冲丢插帧兜底",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::HardwarePllLocked => 1,
            Self::SoftwareAsrcResample => 2,
            Self::SlipBufferFallback => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aes67StreamSpec {
    pub stream_id: String,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub packet_time_us: u32,
    pub link_offset_us: u32,
    pub rtp_timestamp_offset: u32,
    pub sync_mode: MediaClockSyncMode,
}

impl Aes67StreamSpec {
    pub fn validate(&self) -> Result<(), PtpDomainClockError> {
        if self.stream_id.trim().is_empty() {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "stream_id".to_string(),
                detail: "音频流标识不能为空".to_string(),
            });
        }
        if !is_supported_audio_sample_rate(self.sample_rate_hz) {
            return Err(PtpDomainClockError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.channels == 0 || self.channels > 64 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "channels".to_string(),
                detail: "单流通道数须在 1 至 64 之间".to_string(),
            });
        }
        if !matches!(self.packet_time_us, 125 | 250 | 333 | 1_000 | 4_000) {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "packet_time_us".to_string(),
                detail: "封包时长须为标准值 125/250/333/1000/4000 us".to_string(),
            });
        }
        if self.link_offset_us < self.packet_time_us || self.link_offset_us > 50_000 {
            return Err(PtpDomainClockError::InvalidNumericParameter {
                field: "link_offset_us".to_string(),
                detail: "链路播放延迟偏移须不小于封包时长且不超过 50000 us".to_string(),
            });
        }
        Ok(())
    }

    pub fn samples_per_packet(&self) -> u32 {
        let num = u64::from(self.sample_rate_hz) * u64::from(self.packet_time_us);
        ((num + 500_000) / 1_000_000) as u32
    }
}

pub fn ptp_ns_to_rtp_timestamp(
    ptp_ns: u64,
    sample_rate_hz: u32,
    rtp_timestamp_offset: u32,
) -> Result<u32, PtpDomainClockError> {
    if !is_supported_audio_sample_rate(sample_rate_hz) {
        return Err(PtpDomainClockError::InvalidSampleRate(sample_rate_hz));
    }
    let ticks = (u128::from(ptp_ns) * u128::from(sample_rate_hz)) / 1_000_000_000u128;
    let wrapped = (ticks & 0xffff_ffff) as u32;
    Ok(wrapped.wrapping_add(rtp_timestamp_offset))
}

#[derive(Clone, Debug, PartialEq)]
pub struct DriftCompensationPlan {
    pub stream_id: String,
    pub measured_drift_ppm: f64,
    pub resample_ratio: f64,
    pub samples_per_packet: u32,
    pub buffer_fill_target_samples: u32,
    pub recommended_link_offset_us: u32,
    pub projected_uncompensated_slip_sec: Option<f64>,
    pub requires_asrc: bool,
    pub link_margin_sufficient: bool,
    pub notes_zh: Vec<String>,
}

pub fn compute_drift_compensation_plan(
    stream: &Aes67StreamSpec,
    measured_drift_ppm: f64,
    pdv_ns: f64,
    lock_state: ClockLockState,
) -> Result<DriftCompensationPlan, PtpDomainClockError> {
    stream.validate()?;
    if !measured_drift_ppm.is_finite() {
        return Err(PtpDomainClockError::InvalidNumericParameter {
            field: "measured_drift_ppm".to_string(),
            detail: "实测漂移率必须为有限实数".to_string(),
        });
    }
    if !pdv_ns.is_finite() || pdv_ns < 0.0 {
        return Err(PtpDomainClockError::InvalidNumericParameter {
            field: "pdv_ns".to_string(),
            detail: "网络包延迟抖动必须为非负有限实数".to_string(),
        });
    }

    let samples_per_packet = stream.samples_per_packet();
    let pdv_us = (pdv_ns / 1_000.0).ceil() as u32;
    let recommended_link_offset_us = stream
        .packet_time_us
        .saturating_mul(2)
        .saturating_add(pdv_us.saturating_mul(3))
        .max(stream.packet_time_us.saturating_add(250));
    let link_margin_sufficient = stream.link_offset_us >= recommended_link_offset_us;

    let buffer_fill_target_samples =
        ((u64::from(stream.sample_rate_hz) * u64::from(stream.link_offset_us)) / 1_000_000) as u32;

    let requires_asrc = match stream.sync_mode {
        MediaClockSyncMode::SoftwareAsrcResample => true,
        MediaClockSyncMode::HardwarePllLocked => lock_state != ClockLockState::Locked,
        MediaClockSyncMode::SlipBufferFallback => false,
    };

    let resample_ratio = if requires_asrc {
        1.0 + measured_drift_ppm * 1.0e-6
    } else {
        1.0
    };

    let projected_uncompensated_slip_sec = if measured_drift_ppm.abs() > 1.0e-6 {
        let half_buf_samples = (buffer_fill_target_samples.max(2) as f64) * 0.5;
        let drift_samples_per_sec =
            (stream.sample_rate_hz as f64) * measured_drift_ppm.abs() * 1.0e-6;
        Some(half_buf_samples / drift_samples_per_sec)
    } else {
        None
    };

    let mut notes_zh = Vec::new();
    if !link_margin_sufficient {
        notes_zh.push(format!(
            "当前链路延迟偏移 {} us 小于建议值 {} us（含 3 倍网络抖动裕量），存在欠载爆音风险",
            stream.link_offset_us, recommended_link_offset_us
        ));
    }
    if stream.sync_mode == MediaClockSyncMode::HardwarePllLocked
        && lock_state != ClockLockState::Locked
    {
        notes_zh.push(format!(
            "PTP 处于「{}」状态，硬件直锁模式自动降级启用临时软件重采样保护",
            lock_state.label_zh()
        ));
    }
    if stream.sync_mode == MediaClockSyncMode::SlipBufferFallback {
        notes_zh.push("当前流采用滑动丢插帧兜底模式，长期漂移将引发周期性微跳变".to_string());
    }

    Ok(DriftCompensationPlan {
        stream_id: stream.stream_id.clone(),
        measured_drift_ppm,
        resample_ratio,
        samples_per_packet,
        buffer_fill_target_samples,
        recommended_link_offset_us,
        projected_uncompensated_slip_sec,
        requires_asrc,
        link_margin_sufficient,
        notes_zh,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct DomainComplianceAuditReport {
    pub domain_number: u8,
    pub profile: AudioNetworkProfile,
    pub grandmaster_id: Option<String>,
    pub lock_state: ClockLockState,
    pub active_nodes: usize,
    pub total_streams: usize,
    pub compliance_score_bps: u16,
    pub passed: bool,
    pub findings_zh: Vec<String>,
    pub fingerprint_fnv1a64: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug)]
pub struct PtpDomainClockCoordinator {
    config: PtpDomainConfig,
    nodes: BTreeMap<String, PtpClockNode>,
    streams: BTreeMap<String, Aes67StreamSpec>,
    estimator: PtpOffsetEstimator,
    servo: PtpClockServo,
    last_election: Option<BmcaElectionResult>,
    audit_events: Vec<String>,
}

impl PtpDomainClockCoordinator {
    pub fn new(
        config: PtpDomainConfig,
        servo_config: ClockServoConfig,
    ) -> Result<Self, PtpDomainClockError> {
        config.validate()?;
        let estimator = PtpOffsetEstimator::new(32, 0.25, 250_000)?;
        let servo = PtpClockServo::new(servo_config)?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
            streams: BTreeMap::new(),
            estimator,
            servo,
            last_election: None,
            audit_events: Vec::new(),
        })
    }

    pub fn config(&self) -> &PtpDomainConfig {
        &self.config
    }

    pub fn nodes(&self) -> &BTreeMap<String, PtpClockNode> {
        &self.nodes
    }

    pub fn streams(&self) -> &BTreeMap<String, Aes67StreamSpec> {
        &self.streams
    }

    pub fn servo(&self) -> &PtpClockServo {
        &self.servo
    }

    pub fn estimator(&self) -> &PtpOffsetEstimator {
        &self.estimator
    }

    pub fn last_election(&self) -> Option<&BmcaElectionResult> {
        self.last_election.as_ref()
    }

    pub fn audit_events(&self) -> &[String] {
        &self.audit_events
    }

    fn record_event(&mut self, msg: String) {
        if self.audit_events.len() >= MAX_AUDIT_LOG_ENTRIES {
            let _ = self.audit_events.remove(0);
        }
        self.audit_events.push(msg);
    }

    pub fn register_node(&mut self, node: PtpClockNode) -> Result<(), PtpDomainClockError> {
        node.validate()?;
        if self.nodes.contains_key(&node.node_id) {
            return Err(PtpDomainClockError::DuplicateNodeId(node.node_id));
        }
        let id = node.node_id.clone();
        self.nodes.insert(id.clone(), node);
        self.record_event(format!("已注册 PTP 节点：{id}"));
        Ok(())
    }

    pub fn set_node_online(
        &mut self,
        node_id: &str,
        online: bool,
    ) -> Result<(), PtpDomainClockError> {
        let node = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| PtpDomainClockError::NodeNotFound(node_id.to_string()))?;
        node.online = online;
        self.record_event(format!(
            "节点「{node_id}」状态切换为{}",
            if online { "在线" } else { "离线" }
        ));
        Ok(())
    }

    pub fn register_stream(&mut self, stream: Aes67StreamSpec) -> Result<(), PtpDomainClockError> {
        stream.validate()?;
        if self.streams.contains_key(&stream.stream_id) {
            return Err(PtpDomainClockError::DuplicateStreamId(stream.stream_id));
        }
        let id = stream.stream_id.clone();
        self.streams.insert(id.clone(), stream);
        self.record_event(format!("已注册媒体流：{id}"));
        Ok(())
    }

    pub fn elect_grandmaster(&mut self) -> Result<BmcaElectionResult, PtpDomainClockError> {
        let res = elect_domain_grandmaster(&self.config, &self.nodes)?;
        self.record_event(format!(
            "BMCA 选举完成：主时钟={}，依据={}",
            res.grandmaster_id,
            res.deciding_factor.label_zh()
        ));
        self.last_election = Some(res.clone());
        Ok(res)
    }

    pub fn ingest_delay_sample(
        &mut self,
        sample: &PtpDelaySample,
        now_ns: u64,
    ) -> Result<(ServoStepOutput, bool), PtpDomainClockError> {
        let (meas, rejected) = self.estimator.push_sample(sample)?;
        if rejected {
            self.record_event(format!(
                "序号 {} 路径延迟 {} ns 判定为网络抖动离群包，已丢弃",
                meas.seq_id, meas.mean_path_delay_ns
            ));
            let current = ServoStepOutput {
                timestamp_ns: now_ns,
                offset_ns: meas.offset_from_master_ns,
                mean_path_delay_ns: meas.mean_path_delay_ns,
                freq_adjust_ppm: self.servo.current_freq_adjust_ppm(),
                phase_step_applied_ns: 0,
                state: self.servo.state(),
                estimated_media_clock_ratio: 1.0 + self.servo.current_freq_adjust_ppm() * 1.0e-6,
            };
            return Ok((current, true));
        }
        let stats = self.estimator.stats()?;
        let out = self.servo.update(
            now_ns,
            meas.offset_from_master_ns,
            meas.mean_path_delay_ns,
            stats.offset_jitter_rms_ns,
        )?;
        Ok((out, false))
    }

    pub fn tick_holdover(
        &mut self,
        delta_ms: u64,
        now_ns: u64,
    ) -> Result<ClockLockState, PtpDomainClockError> {
        let state = self.servo.advance_holdover(delta_ms, now_ns)?;
        self.record_event(format!(
            "保持模式推进 {delta_ms} ms，累计 {} ms，状态={}",
            self.servo.holdover_elapsed_ms(),
            state.label_zh()
        ));
        Ok(state)
    }

    pub fn plan_all_streams(
        &self,
    ) -> Result<BTreeMap<String, DriftCompensationPlan>, PtpDomainClockError> {
        let pdv_ns = match self.estimator.stats() {
            Ok(s) => s.pdv_ns,
            Err(_) => 0.0,
        };
        let drift_ppm = self.servo.current_freq_adjust_ppm();
        let lock_state = self.servo.state();
        let mut plans = BTreeMap::new();
        for (id, stream) in &self.streams {
            let plan = compute_drift_compensation_plan(stream, drift_ppm, pdv_ns, lock_state)?;
            plans.insert(id.clone(), plan);
        }
        Ok(plans)
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS_64;
        fnv_u8(&mut h, self.config.domain_number);
        fnv_u8(&mut h, self.config.version.code());
        fnv_u8(&mut h, self.config.profile.code());
        fnv_u8(&mut h, self.config.delay_mechanism.code());
        fnv_u8(&mut h, self.config.transport.code());
        fnv_u8(&mut h, self.config.ptp_dscp.dscp_value());
        fnv_u8(&mut h, self.config.media_dscp.dscp_value());
        fnv_u32(&mut h, self.config.sample_rate_hz);
        fnv_u8(&mut h, self.servo.state().code());

        for (id, node) in &self.nodes {
            fnv_bytes(&mut h, id.as_bytes());
            fnv_bytes(&mut h, node.clock_identity.as_bytes());
            fnv_u8(&mut h, node.domain_number);
            fnv_u8(&mut h, node.priority1);
            fnv_u8(&mut h, node.quality.clock_class);
            fnv_u8(&mut h, node.quality.clock_accuracy);
            fnv_u16(&mut h, node.quality.offset_scaled_log_variance);
            fnv_u8(&mut h, node.priority2);
            fnv_u8(&mut h, u8::from(node.online));
        }

        for (id, stream) in &self.streams {
            fnv_bytes(&mut h, id.as_bytes());
            fnv_u32(&mut h, stream.sample_rate_hz);
            fnv_u16(&mut h, stream.channels);
            fnv_u32(&mut h, stream.packet_time_us);
            fnv_u32(&mut h, stream.link_offset_us);
            fnv_u8(&mut h, stream.sync_mode.code());
        }
        h
    }

    pub fn audit_domain(&self) -> Result<DomainComplianceAuditReport, PtpDomainClockError> {
        self.config.validate()?;
        let mut score_bps: i32 = 10_000;
        let mut findings_zh = Vec::new();
        let mut unique_identities = BTreeSet::new();

        for (id, node) in &self.nodes {
            if !unique_identities.insert(node.clock_identity) {
                return Err(PtpDomainClockError::InvariantViolation(format!(
                    "节点「{id}」与其他节点存在重复的 ClockIdentity：{}",
                    node.clock_identity.to_hex()
                )));
            }
        }

        let active_nodes = self.nodes.values().filter(|n| n.online).count();
        let grandmaster_id = match elect_domain_grandmaster(&self.config, &self.nodes) {
            Ok(res) => {
                for w in res.warnings_zh {
                    score_bps -= 500;
                    findings_zh.push(w);
                }
                Some(res.grandmaster_id)
            }
            Err(err) => {
                score_bps -= 3_500;
                findings_zh.push(err.message_zh());
                None
            }
        };

        if self.config.ptp_dscp.dscp_value() < DscpMarking::Ef46.dscp_value() {
            score_bps -= 1_000;
            findings_zh.push(format!(
                "PTP 报文 QoS 优先级偏低（当前 {}），建议不低于 EF (46)",
                self.config.ptp_dscp.label_zh()
            ));
        }

        match self.servo.state() {
            ClockLockState::Locked => {}
            ClockLockState::Holdover => {
                score_bps -= 1_500;
                findings_zh.push(format!(
                    "时钟处于保持模式，已持续 {} ms，预测相位漂移 {:.1} ns",
                    self.servo.holdover_elapsed_ms(),
                    self.servo.holdover_projected_phase_error_ns()
                ));
            }
            ClockLockState::Faulted => {
                score_bps -= 4_000;
                findings_zh.push("时钟伺服处于故障状态，禁止执行关键录制与同步输出".to_string());
            }
            other => {
                score_bps -= 1_200;
                findings_zh.push(format!("时钟尚未锁定，当前状态：{}", other.label_zh()));
            }
        }

        let plans = self.plan_all_streams()?;
        for plan in plans.values() {
            if !plan.link_margin_sufficient {
                score_bps -= 1_000;
                findings_zh.push(format!(
                    "流「{}」链路播放延迟裕量不足，建议提升至 {} us 以上",
                    plan.stream_id, plan.recommended_link_offset_us
                ));
            }
        }

        let clamped_score = score_bps.clamp(0, 10_000) as u16;
        let passed = clamped_score >= 8_000
            && grandmaster_id.is_some()
            && self.servo.state() != ClockLockState::Faulted;
        let fingerprint = self.state_fingerprint();
        let summary_zh = format!(
            "PTP 域 {}（{}）审计{}：合规分 {} bps，在线节点 {} 个，流 {} 条，当前锁定状态「{}」",
            self.config.domain_number,
            self.config.profile.label_zh(),
            if passed { "通过" } else { "存在告警" },
            clamped_score,
            active_nodes,
            self.streams.len(),
            self.servo.state().label_zh()
        );

        Ok(DomainComplianceAuditReport {
            domain_number: self.config.domain_number,
            profile: self.config.profile,
            grandmaster_id,
            lock_state: self.servo.state(),
            active_nodes,
            total_streams: self.streams.len(),
            compliance_score_bps: clamped_score,
            passed,
            findings_zh,
            fingerprint_fnv1a64: fingerprint,
            summary_zh,
        })
    }
}

fn fnv_bytes(h: &mut u64, data: &[u8]) {
    for b in data {
        *h ^= u64::from(*b);
        *h = h.wrapping_mul(FNV_PRIME_64);
    }
}

fn fnv_u8(h: &mut u64, v: u8) {
    fnv_bytes(h, &[v]);
}

fn fnv_u16(h: &mut u64, v: u16) {
    fnv_bytes(h, &v.to_le_bytes());
}

fn fnv_u32(h: &mut u64, v: u32) {
    fnv_bytes(h, &v.to_le_bytes());
}

#[cfg(test)]
mod tests;
