use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvbTrafficClass {
    ClassA,
    ClassB,
}

impl AvbTrafficClass {
    pub fn observation_interval_us(self) -> u32 {
        match self {
            Self::ClassA => 125,
            Self::ClassB => 250,
        }
    }

    pub fn max_transit_time_us(self) -> u32 {
        match self {
            Self::ClassA => 2_000,
            Self::ClassB => 50_000,
        }
    }

    pub fn max_transit_time_ns(self) -> u64 {
        u64::from(self.max_transit_time_us()) * 1_000
    }

    pub fn default_pcp(self) -> u8 {
        match self {
            Self::ClassA => 3,
            Self::ClassB => 2,
        }
    }

    pub fn max_hops(self) -> u8 {
        7
    }

    pub fn frames_per_second(self) -> u32 {
        match self {
            Self::ClassA => 8_000,
            Self::ClassB => 4_000,
        }
    }

    pub fn default_vlan_id(self) -> u16 {
        2
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassA => "A类流",
            Self::ClassB => "B类流",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvbLinkSpeedMbps {
    FastEthernet100,
    Gigabit1000,
    MultiGig2500,
    MultiGig5000,
    TenGig10000,
}

impl AvbLinkSpeedMbps {
    pub fn mbps(self) -> u32 {
        match self {
            Self::FastEthernet100 => 100,
            Self::Gigabit1000 => 1_000,
            Self::MultiGig2500 => 2_500,
            Self::MultiGig5000 => 5_000,
            Self::TenGig10000 => 10_000,
        }
    }

    pub fn bps(self) -> u64 {
        u64::from(self.mbps()) * 1_000_000
    }

    pub fn default_max_reservation_bps(self) -> u64 {
        self.bps() * 75 / 100
    }

    pub fn frame_transmission_time_ns(self, wire_bytes: u32) -> u64 {
        let bits = u64::from(wire_bytes) * 8;
        let scaled = bits.saturating_mul(1_000_000_000);
        let speed = self.bps();
        scaled.div_ceil(speed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvtpStreamFormat {
    Pcm16,
    Pcm24,
    Pcm32,
    Float32,
}

impl AvtpStreamFormat {
    pub fn bytes_per_sample(self) -> u16 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24 => 3,
            Self::Pcm32 | Self::Float32 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pcm16 => "PCM 16位",
            Self::Pcm24 => "PCM 24位",
            Self::Pcm32 => "PCM 32位整数",
            Self::Float32 => "IEEE 32位浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SrpFailureCode {
    InsufficientBandwidth,
    InsufficientBridgeResources,
    InsufficientBandwidthForTrafficClass,
    StreamIdAlreadyInUse,
    StreamDestinationAddressAlreadyInUse,
    StreamPreemptedByHigherRank,
    ReportedLatencyExceedsMax,
    EgressPortNotAvbCapable,
    UseDifferentDestinationAddress,
    OutOfMsrpResources,
}

impl SrpFailureCode {
    pub fn code_number(self) -> u8 {
        match self {
            Self::InsufficientBandwidth => 1,
            Self::InsufficientBridgeResources => 2,
            Self::InsufficientBandwidthForTrafficClass => 3,
            Self::StreamIdAlreadyInUse => 4,
            Self::StreamDestinationAddressAlreadyInUse => 5,
            Self::StreamPreemptedByHigherRank => 6,
            Self::ReportedLatencyExceedsMax => 7,
            Self::EgressPortNotAvbCapable => 8,
            Self::UseDifferentDestinationAddress => 9,
            Self::OutOfMsrpResources => 10,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InsufficientBandwidth => "端口总预留带宽不足",
            Self::InsufficientBridgeResources => "网桥资源不足",
            Self::InsufficientBandwidthForTrafficClass => "指定流量类别带宽不足",
            Self::StreamIdAlreadyInUse => "流标识已被占用",
            Self::StreamDestinationAddressAlreadyInUse => "流目的MAC地址已被占用",
            Self::StreamPreemptedByHigherRank => "流已被更高优先级流抢占",
            Self::ReportedLatencyExceedsMax => "累计传输延迟超出流量类别上限",
            Self::EgressPortNotAvbCapable => "出口端口不支持AVB能力",
            Self::UseDifferentDestinationAddress => "请改用其他目的MAC地址",
            Self::OutOfMsrpResources => "MSRP协议表项资源耗尽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AvbStreamId(u64);

impl AvbStreamId {
    pub fn new(mac_bytes: [u8; 6], unique_id: u16) -> Self {
        let mut value = 0_u64;
        for byte in mac_bytes {
            value = (value << 8) | u64::from(byte);
        }
        value = (value << 16) | u64::from(unique_id);
        Self(value)
    }

    pub fn from_u64(raw: u64) -> Self {
        Self(raw)
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }

    pub fn mac_bytes(self) -> [u8; 6] {
        [
            ((self.0 >> 56) & 0xFF) as u8,
            ((self.0 >> 48) & 0xFF) as u8,
            ((self.0 >> 40) & 0xFF) as u8,
            ((self.0 >> 32) & 0xFF) as u8,
            ((self.0 >> 24) & 0xFF) as u8,
            ((self.0 >> 16) & 0xFF) as u8,
        ]
    }

    pub fn unique_id(self) -> u16 {
        (self.0 & 0xFFFF) as u16
    }
}

impl fmt::Display for AvbStreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016X}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvbReservationError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidVlanId {
        vlan_id: u16,
    },
    InvalidDestinationMac {
        mac: [u8; 6],
    },
    InvalidHopCount {
        hops: u8,
        max_hops: u8,
    },
    InvalidReservationPercent {
        percent: u8,
    },
    InvalidClassLimits {
        class_a_percent: u8,
        class_b_percent: u8,
        total_percent: u8,
    },
    PayloadExceedsMtu {
        payload_bytes: u32,
        mtu_bytes: u32,
    },
    InvalidOverheadBytes {
        overhead_bytes: u16,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    EmptyListenerId,
    StreamNotFound {
        stream_id: AvbStreamId,
    },
    SrpRejected {
        code: SrpFailureCode,
        detail: String,
    },
}

impl fmt::Display for AvbReservationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "不支持的音频采样率：{} Hz", sample_rate_hz)
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的音频通道数：{}（允许范围 1 至 128）", channels)
            }
            Self::InvalidVlanId { vlan_id } => {
                write!(f, "无效的VLAN标识：{}（允许范围 1 至 4094）", vlan_id)
            }
            Self::InvalidDestinationMac { mac } => {
                write!(
                    f,
                    "目的MAC地址 {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X} 不是合法组播地址",
                    mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
                )
            }
            Self::InvalidHopCount { hops, max_hops } => {
                write!(f, "跳数 {} 超出允许范围（1 至 {}）", hops, max_hops)
            }
            Self::InvalidReservationPercent { percent } => {
                write!(
                    f,
                    "端口最大预留带宽比例 {}% 无效（允许范围 1% 至 80%）",
                    percent
                )
            }
            Self::InvalidClassLimits {
                class_a_percent,
                class_b_percent,
                total_percent,
            } => {
                write!(
                    f,
                    "类别带宽上限配置冲突：A类 {}% + B类 {}% 超过总上限 {}%",
                    class_a_percent, class_b_percent, total_percent
                )
            }
            Self::PayloadExceedsMtu {
                payload_bytes,
                mtu_bytes,
            } => {
                write!(
                    f,
                    "单帧负载 {} 字节超过以太网MTU上限 {} 字节",
                    payload_bytes, mtu_bytes
                )
            }
            Self::InvalidOverheadBytes { overhead_bytes } => {
                write!(f, "帧开销 {} 字节过小（至少需要 42 字节）", overhead_bytes)
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "计算发生整数溢出：{}", context)
            }
            Self::EmptyListenerId => write!(f, "接收端标识不能为空"),
            Self::StreamNotFound { stream_id } => {
                write!(f, "未找到对应的AVB流预留记录：{}", stream_id)
            }
            Self::SrpRejected { code, detail } => {
                write!(
                    f,
                    "SRP预留被拒绝（错误码 {} - {}）：{}",
                    code.code_number(),
                    code.label_zh(),
                    detail
                )
            }
        }
    }
}

impl Error for AvbReservationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrpStreamDescriptor {
    pub stream_id: AvbStreamId,
    pub dest_mac: [u8; 6],
    pub vlan_id: u16,
    pub traffic_class: AvbTrafficClass,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub format: AvtpStreamFormat,
    pub rank_emergency: bool,
    pub max_hops: u8,
    pub overhead_bytes: u16,
}

impl SrpStreamDescriptor {
    pub fn default_overhead_bytes() -> u16 {
        84
    }

    pub fn validate(&self) -> Result<(), AvbReservationError> {
        let valid_sr = matches!(
            self.sample_rate_hz,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        );
        if !valid_sr {
            return Err(AvbReservationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > 128 {
            return Err(AvbReservationError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.vlan_id == 0 || self.vlan_id > 4094 {
            return Err(AvbReservationError::InvalidVlanId {
                vlan_id: self.vlan_id,
            });
        }
        if (self.dest_mac[0] & 0x01) == 0 {
            return Err(AvbReservationError::InvalidDestinationMac { mac: self.dest_mac });
        }
        let max_allowed_hops = self.traffic_class.max_hops();
        if self.max_hops == 0 || self.max_hops > max_allowed_hops {
            return Err(AvbReservationError::InvalidHopCount {
                hops: self.max_hops,
                max_hops: max_allowed_hops,
            });
        }
        if self.overhead_bytes < 42 {
            return Err(AvbReservationError::InvalidOverheadBytes {
                overhead_bytes: self.overhead_bytes,
            });
        }
        let _ = self.payload_bytes_per_frame()?;
        Ok(())
    }

    pub fn samples_per_interval(&self) -> Result<u32, AvbReservationError> {
        let fps = self.traffic_class.frames_per_second();
        Ok(self.sample_rate_hz.div_ceil(fps))
    }

    pub fn payload_bytes_per_frame(&self) -> Result<u16, AvbReservationError> {
        let samples = self.samples_per_interval()?;
        let per_frame = samples
            .checked_mul(u32::from(self.channels))
            .and_then(|v| v.checked_mul(u32::from(self.format.bytes_per_sample())))
            .ok_or(AvbReservationError::ArithmeticOverflow {
                context: "单帧音频负载字节数",
            })?;
        let mtu = 1_500_u32;
        if per_frame > mtu {
            return Err(AvbReservationError::PayloadExceedsMtu {
                payload_bytes: per_frame,
                mtu_bytes: mtu,
            });
        }
        Ok(per_frame as u16)
    }

    pub fn wire_bytes_per_frame(&self) -> Result<u32, AvbReservationError> {
        let payload = u32::from(self.payload_bytes_per_frame()?);
        payload.checked_add(u32::from(self.overhead_bytes)).ok_or(
            AvbReservationError::ArithmeticOverflow {
                context: "单帧链路层总字节数",
            },
        )
    }

    pub fn required_bandwidth_bps(&self) -> Result<u64, AvbReservationError> {
        let wire_bytes = u64::from(self.wire_bytes_per_frame()?);
        let fps = u64::from(self.traffic_class.frames_per_second());
        wire_bytes
            .checked_mul(8)
            .and_then(|bits| bits.checked_mul(fps))
            .ok_or(AvbReservationError::ArithmeticOverflow {
                context: "所需预留带宽",
            })
    }

    pub fn required_idle_slope_bps(&self) -> Result<u64, AvbReservationError> {
        self.required_bandwidth_bps()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SrpListenerState {
    None,
    AskingFailed,
    Ready,
    ReadyFailed,
}

impl SrpListenerState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无接收端",
            Self::AskingFailed => "请求失败",
            Self::Ready => "已就绪",
            Self::ReadyFailed => "部分就绪部分失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrpReservationRecord {
    pub descriptor: SrpStreamDescriptor,
    pub hops: u8,
    pub wire_bytes_per_frame: u32,
    pub required_bandwidth_bps: u64,
    pub idle_slope_bps: u64,
    pub accumulated_latency_ns: u64,
    pub listener_states: BTreeMap<String, SrpListenerState>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentationTimePlan {
    pub stream_id: AvbStreamId,
    pub traffic_class: AvbTrafficClass,
    pub class_max_transit_ns: u64,
    pub accumulated_latency_ns: u64,
    pub talker_processing_ns: u64,
    pub listener_processing_ns: u64,
    pub safety_margin_ns: u64,
    pub offset_ns: u64,
    pub offset_samples: u64,
    pub within_class_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AvbPortAuditSnapshot {
    pub port_name: String,
    pub link_speed_mbps: u32,
    pub max_total_bps: u64,
    pub reserved_total_bps: u64,
    pub reserved_class_a_bps: u64,
    pub reserved_class_b_bps: u64,
    pub active_stream_count: usize,
    pub total_utilization_ratio: f64,
    pub class_a_stream_ids: BTreeSet<u64>,
    pub class_b_stream_ids: BTreeSet<u64>,
    pub cbs_idle_slope_class_a_bps: u64,
    pub cbs_idle_slope_class_b_bps: u64,
    pub cbs_send_slope_class_a_bps: i64,
    pub cbs_send_slope_class_b_bps: i64,
}

#[derive(Debug, Clone)]
pub struct AvbPortBudget {
    port_name: String,
    link_speed: AvbLinkSpeedMbps,
    avb_capable: bool,
    max_reservation_percent: u8,
    class_a_limit_percent: u8,
    class_b_limit_percent: u8,
    hop_delay_ns: u64,
    reservations: BTreeMap<u64, SrpReservationRecord>,
    used_dest_macs: BTreeSet<[u8; 6]>,
}

impl AvbPortBudget {
    pub fn new(
        port_name: impl Into<String>,
        link_speed: AvbLinkSpeedMbps,
        avb_capable: bool,
        hop_delay_ns: u64,
    ) -> Self {
        Self {
            port_name: port_name.into(),
            link_speed,
            avb_capable,
            max_reservation_percent: 75,
            class_a_limit_percent: 50,
            class_b_limit_percent: 25,
            hop_delay_ns,
            reservations: BTreeMap::new(),
            used_dest_macs: BTreeSet::new(),
        }
    }

    pub fn with_limits(
        mut self,
        max_reservation_percent: u8,
        class_a_limit_percent: u8,
        class_b_limit_percent: u8,
    ) -> Result<Self, AvbReservationError> {
        if max_reservation_percent == 0 || max_reservation_percent > 80 {
            return Err(AvbReservationError::InvalidReservationPercent {
                percent: max_reservation_percent,
            });
        }
        let sum = u16::from(class_a_limit_percent) + u16::from(class_b_limit_percent);
        if sum > u16::from(max_reservation_percent) {
            return Err(AvbReservationError::InvalidClassLimits {
                class_a_percent: class_a_limit_percent,
                class_b_percent: class_b_limit_percent,
                total_percent: max_reservation_percent,
            });
        }
        self.max_reservation_percent = max_reservation_percent;
        self.class_a_limit_percent = class_a_limit_percent;
        self.class_b_limit_percent = class_b_limit_percent;
        Ok(self)
    }

    pub fn port_name(&self) -> &str {
        &self.port_name
    }

    pub fn link_speed(&self) -> AvbLinkSpeedMbps {
        self.link_speed
    }

    pub fn avb_capable(&self) -> bool {
        self.avb_capable
    }

    pub fn max_total_bps(&self) -> u64 {
        self.link_speed.bps() * u64::from(self.max_reservation_percent) / 100
    }

    pub fn max_class_bps(&self, traffic_class: AvbTrafficClass) -> u64 {
        let pct = match traffic_class {
            AvbTrafficClass::ClassA => self.class_a_limit_percent,
            AvbTrafficClass::ClassB => self.class_b_limit_percent,
        };
        self.link_speed.bps() * u64::from(pct) / 100
    }

    pub fn reserved_bps_total(&self) -> u64 {
        self.reservations
            .values()
            .filter(|rec| rec.active)
            .map(|rec| rec.required_bandwidth_bps)
            .fold(0_u64, u64::saturating_add)
    }

    pub fn reserved_bps_for_class(&self, traffic_class: AvbTrafficClass) -> u64 {
        self.reservations
            .values()
            .filter(|rec| rec.active && rec.descriptor.traffic_class == traffic_class)
            .map(|rec| rec.required_bandwidth_bps)
            .fold(0_u64, u64::saturating_add)
    }

    pub fn remaining_bps_total(&self) -> u64 {
        self.max_total_bps()
            .saturating_sub(self.reserved_bps_total())
    }

    pub fn remaining_bps_for_class(&self, traffic_class: AvbTrafficClass) -> u64 {
        self.max_class_bps(traffic_class)
            .saturating_sub(self.reserved_bps_for_class(traffic_class))
    }

    pub fn compute_accumulated_latency_ns(&self, hops: u8, wire_bytes: u32) -> u64 {
        let tx_ns = self.link_speed.frame_transmission_time_ns(wire_bytes);
        let per_hop = self.hop_delay_ns.saturating_add(tx_ns);
        u64::from(hops).saturating_mul(per_hop)
    }

    pub fn reserve_stream(
        &mut self,
        descriptor: SrpStreamDescriptor,
        hops: u8,
    ) -> Result<SrpReservationRecord, AvbReservationError> {
        if !self.avb_capable {
            return Err(AvbReservationError::SrpRejected {
                code: SrpFailureCode::EgressPortNotAvbCapable,
                detail: format!("端口 {} 未启用AVB/TSN能力", self.port_name),
            });
        }
        descriptor.validate()?;
        if hops == 0 || hops > descriptor.max_hops {
            return Err(AvbReservationError::InvalidHopCount {
                hops,
                max_hops: descriptor.max_hops,
            });
        }

        let id_key = descriptor.stream_id.as_u64();
        if self.reservations.contains_key(&id_key) {
            return Err(AvbReservationError::SrpRejected {
                code: SrpFailureCode::StreamIdAlreadyInUse,
                detail: format!("流标识 {} 已存在", descriptor.stream_id),
            });
        }
        if self.used_dest_macs.contains(&descriptor.dest_mac) {
            return Err(AvbReservationError::SrpRejected {
                code: SrpFailureCode::StreamDestinationAddressAlreadyInUse,
                detail: format!(
                    "目的MAC {:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X} 已被占用",
                    descriptor.dest_mac[0],
                    descriptor.dest_mac[1],
                    descriptor.dest_mac[2],
                    descriptor.dest_mac[3],
                    descriptor.dest_mac[4],
                    descriptor.dest_mac[5]
                ),
            });
        }

        let wire_bytes = descriptor.wire_bytes_per_frame()?;
        let required_bps = descriptor.required_bandwidth_bps()?;
        let latency_ns = self.compute_accumulated_latency_ns(hops, wire_bytes);
        if latency_ns > descriptor.traffic_class.max_transit_time_ns() {
            return Err(AvbReservationError::SrpRejected {
                code: SrpFailureCode::ReportedLatencyExceedsMax,
                detail: format!(
                    "累计延迟 {} ns 超过 {} 上限 {} ns",
                    latency_ns,
                    descriptor.traffic_class.label_zh(),
                    descriptor.traffic_class.max_transit_time_ns()
                ),
            });
        }

        let class_remaining = self.remaining_bps_for_class(descriptor.traffic_class);
        let total_remaining = self.remaining_bps_total();
        if required_bps > class_remaining || required_bps > total_remaining {
            if descriptor.rank_emergency {
                self.try_preempt_for_emergency(descriptor.traffic_class, required_bps)?;
            } else if required_bps > class_remaining {
                return Err(AvbReservationError::SrpRejected {
                    code: SrpFailureCode::InsufficientBandwidthForTrafficClass,
                    detail: format!(
                        "{} 需要 {} bps，当前仅剩 {} bps",
                        descriptor.traffic_class.label_zh(),
                        required_bps,
                        class_remaining
                    ),
                });
            } else {
                return Err(AvbReservationError::SrpRejected {
                    code: SrpFailureCode::InsufficientBandwidth,
                    detail: format!(
                        "端口 {} 需要 {} bps，当前总剩余 {} bps",
                        self.port_name, required_bps, total_remaining
                    ),
                });
            }
        }

        let record = SrpReservationRecord {
            descriptor: descriptor.clone(),
            hops,
            wire_bytes_per_frame: wire_bytes,
            required_bandwidth_bps: required_bps,
            idle_slope_bps: descriptor.required_idle_slope_bps()?,
            accumulated_latency_ns: latency_ns,
            listener_states: BTreeMap::new(),
            active: true,
        };
        self.used_dest_macs.insert(descriptor.dest_mac);
        self.reservations.insert(id_key, record.clone());
        Ok(record)
    }

    fn try_preempt_for_emergency(
        &mut self,
        traffic_class: AvbTrafficClass,
        needed_bps: u64,
    ) -> Result<(), AvbReservationError> {
        let mut candidates: Vec<(u64, u64)> = self
            .reservations
            .iter()
            .filter(|(_, rec)| {
                rec.active
                    && !rec.descriptor.rank_emergency
                    && rec.descriptor.traffic_class == traffic_class
            })
            .map(|(id, rec)| (*id, rec.required_bandwidth_bps))
            .collect();
        candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let mut victims: Vec<u64> = Vec::new();
        let mut projected_class = self.remaining_bps_for_class(traffic_class);
        let mut projected_total = self.remaining_bps_total();
        for (id, bw) in candidates {
            if projected_class >= needed_bps && projected_total >= needed_bps {
                break;
            }
            victims.push(id);
            projected_class = projected_class.saturating_add(bw);
            projected_total = projected_total.saturating_add(bw);
        }

        if projected_class < needed_bps || projected_total < needed_bps {
            return Err(AvbReservationError::SrpRejected {
                code: SrpFailureCode::InsufficientBandwidth,
                detail: format!("紧急高优先级流仍无法获得所需带宽 {} bps", needed_bps),
            });
        }

        for id in victims {
            if let Some(rec) = self.reservations.get_mut(&id) {
                rec.active = false;
                self.used_dest_macs.remove(&rec.descriptor.dest_mac);
            }
        }
        Ok(())
    }

    pub fn release_stream(
        &mut self,
        stream_id: AvbStreamId,
    ) -> Result<SrpReservationRecord, AvbReservationError> {
        let rec = self
            .reservations
            .remove(&stream_id.as_u64())
            .ok_or(AvbReservationError::StreamNotFound { stream_id })?;
        self.used_dest_macs.remove(&rec.descriptor.dest_mac);
        Ok(rec)
    }

    pub fn get_stream(&self, stream_id: AvbStreamId) -> Option<&SrpReservationRecord> {
        self.reservations.get(&stream_id.as_u64())
    }

    pub fn register_listener(
        &mut self,
        stream_id: AvbStreamId,
        listener_id: &str,
        state: SrpListenerState,
    ) -> Result<(), AvbReservationError> {
        if listener_id.trim().is_empty() {
            return Err(AvbReservationError::EmptyListenerId);
        }
        let rec = self
            .reservations
            .get_mut(&stream_id.as_u64())
            .ok_or(AvbReservationError::StreamNotFound { stream_id })?;
        rec.listener_states.insert(listener_id.to_owned(), state);
        Ok(())
    }

    pub fn plan_presentation_time_ns(
        &self,
        stream_id: AvbStreamId,
        talker_processing_ns: u64,
        listener_processing_ns: u64,
        safety_margin_ns: u64,
    ) -> Result<PresentationTimePlan, AvbReservationError> {
        let rec = self
            .reservations
            .get(&stream_id.as_u64())
            .ok_or(AvbReservationError::StreamNotFound { stream_id })?;
        let offset_ns = rec
            .accumulated_latency_ns
            .checked_add(talker_processing_ns)
            .and_then(|v| v.checked_add(listener_processing_ns))
            .and_then(|v| v.checked_add(safety_margin_ns))
            .ok_or(AvbReservationError::ArithmeticOverflow {
                context: "呈现时间偏移计算",
            })?;
        let class_max_transit_ns = rec.descriptor.traffic_class.max_transit_time_ns();
        let sr = u64::from(rec.descriptor.sample_rate_hz);
        let offset_samples = offset_ns.saturating_mul(sr).div_ceil(1_000_000_000);
        Ok(PresentationTimePlan {
            stream_id,
            traffic_class: rec.descriptor.traffic_class,
            class_max_transit_ns,
            accumulated_latency_ns: rec.accumulated_latency_ns,
            talker_processing_ns,
            listener_processing_ns,
            safety_margin_ns,
            offset_ns,
            offset_samples,
            within_class_budget: offset_ns <= class_max_transit_ns,
        })
    }

    pub fn audit_snapshot(&self) -> AvbPortAuditSnapshot {
        let mut class_a_stream_ids = BTreeSet::new();
        let mut class_b_stream_ids = BTreeSet::new();
        let mut reserved_class_a_bps = 0_u64;
        let mut reserved_class_b_bps = 0_u64;
        let mut active_stream_count = 0_usize;

        for (id, rec) in &self.reservations {
            if !rec.active {
                continue;
            }
            active_stream_count += 1;
            match rec.descriptor.traffic_class {
                AvbTrafficClass::ClassA => {
                    class_a_stream_ids.insert(*id);
                    reserved_class_a_bps =
                        reserved_class_a_bps.saturating_add(rec.required_bandwidth_bps);
                }
                AvbTrafficClass::ClassB => {
                    class_b_stream_ids.insert(*id);
                    reserved_class_b_bps =
                        reserved_class_b_bps.saturating_add(rec.required_bandwidth_bps);
                }
            }
        }

        let reserved_total_bps = reserved_class_a_bps.saturating_add(reserved_class_b_bps);
        let max_total_bps = self.max_total_bps();
        let total_utilization_ratio = if max_total_bps == 0 {
            0.0
        } else {
            reserved_total_bps as f64 / max_total_bps as f64
        };
        let speed_i64 = i64::try_from(self.link_speed.bps()).unwrap_or(i64::MAX);
        let idle_a_i64 = i64::try_from(reserved_class_a_bps).unwrap_or(i64::MAX);
        let idle_b_i64 = i64::try_from(reserved_class_b_bps).unwrap_or(i64::MAX);

        AvbPortAuditSnapshot {
            port_name: self.port_name.clone(),
            link_speed_mbps: self.link_speed.mbps(),
            max_total_bps,
            reserved_total_bps,
            reserved_class_a_bps,
            reserved_class_b_bps,
            active_stream_count,
            total_utilization_ratio,
            class_a_stream_ids,
            class_b_stream_ids,
            cbs_idle_slope_class_a_bps: reserved_class_a_bps,
            cbs_idle_slope_class_b_bps: reserved_class_b_bps,
            cbs_send_slope_class_a_bps: idle_a_i64.saturating_sub(speed_i64),
            cbs_send_slope_class_b_bps: idle_b_i64.saturating_sub(speed_i64),
        }
    }
}

#[cfg(test)]
mod tests;
