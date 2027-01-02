use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_ETHERNET_MTU_BYTES: usize = 1500;
const AVTP_AAF_HEADER_BYTES: usize = 24;
const ETHERNET_L2_VLAN_OVERHEAD_BYTES: usize = 22;
const ETHERNET_MIN_L2_VLAN_FRAME_BYTES: usize = 68;
const ETHERNET_L1_FRAMING_OVERHEAD_BYTES: usize = 20;
const MAX_SR_BANDWIDTH_PERCENT: u8 = 75;
const MILAN_MAX_CHANNELS_PER_STREAM: u16 = 64;
const NS_PER_SECOND: u64 = 1_000_000_000;
const CLASS_A_FPS: u64 = 8_000;
const CLASS_B_FPS: u64 = 4_000;
const CLASS_A_MAX_TRANSIT_NS: u64 = 2_000_000;
const CLASS_B_MAX_TRANSIT_NS: u64 = 50_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvbMilanError {
    InvalidLinkSpeed(u64),
    InvalidSrBandwidthPercent(u8),
    InvalidClassQuotaSplit {
        class_a_percent: u8,
        class_b_percent: u8,
        max_total_percent: u8,
    },
    InvalidChannelCount(u16),
    InvalidMaxIntervalFrames(u16),
    FramePayloadExceedsMtu {
        payload_bytes: usize,
        max_mtu_bytes: usize,
    },
    DuplicateStreamId(StreamId),
    StreamNotFound(StreamId),
    EmptyEndpointName,
    InvalidVlanId(u16),
    InvalidPresentationMargin,
    BandwidthExceeded {
        stream_id: StreamId,
        sr_class: SrClass,
        required_bps: u64,
        available_bps: u64,
    },
    TalkerNotAdvertising(StreamId),
    RedundancyPairMismatch(String),
    DuplicateRedundancyPair(String),
    RedundancyPairNotFound(String),
    PresentationAlignmentOutOfTolerance {
        max_delta_ns: u64,
        tolerance_ns: u64,
    },
    EmptyAlignmentGroup,
}

impl fmt::Display for AvbMilanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLinkSpeed(bps) => {
                write!(f, "链路速率无效：{} bps，必须大于 0", bps)
            }
            Self::InvalidSrBandwidthPercent(pct) => {
                write!(
                    f,
                    "流预留带宽上限百分比无效：{}%，必须在 1% 至 75% 之间",
                    pct
                )
            }
            Self::InvalidClassQuotaSplit {
                class_a_percent,
                class_b_percent,
                max_total_percent,
            } => write!(
                f,
                "Class A ({}%) 与 Class B ({}%) 配额之和超出总流预留上限 ({}%)",
                class_a_percent, class_b_percent, max_total_percent
            ),
            Self::InvalidChannelCount(ch) => write!(
                f,
                "音频通道数无效：{}，必须在 1 至 {} 之间",
                ch, MILAN_MAX_CHANNELS_PER_STREAM
            ),
            Self::InvalidMaxIntervalFrames(frames) => {
                write!(f, "每观测周期最大帧数无效：{}，必须在 1 至 8 之间", frames)
            }
            Self::FramePayloadExceedsMtu {
                payload_bytes,
                max_mtu_bytes,
            } => write!(
                f,
                "AVTP 帧载荷大小 {} 字节超出标准以太网 MTU 上限 {} 字节",
                payload_bytes, max_mtu_bytes
            ),
            Self::DuplicateStreamId(id) => write!(f, "流标识 {} 已存在，禁止重复声明", id),
            Self::StreamNotFound(id) => write!(f, "未找到指定的 AVB 流标识 {}", id),
            Self::EmptyEndpointName => write!(f, "监听端点名称不能为空"),
            Self::InvalidVlanId(vid) => write!(f, "VLAN 标识无效：{}，必须在 1 至 4094 之间", vid),
            Self::InvalidPresentationMargin => {
                write!(f, "呈现时间规划参数无效：内部延迟或安全余量超出合理范围")
            }
            Self::BandwidthExceeded {
                stream_id,
                sr_class,
                required_bps,
                available_bps,
            } => write!(
                f,
                "流 {}（{}）带宽预留失败：需求 {} bps，剩余可用 {} bps",
                stream_id, sr_class, required_bps, available_bps
            ),
            Self::TalkerNotAdvertising(id) => {
                write!(f, "流 {} 的声明者未处于有效广播状态，无法完成监听预留", id)
            }
            Self::RedundancyPairMismatch(reason) => {
                write!(f, "主备双网冗余对配置不一致：{}", reason)
            }
            Self::DuplicateRedundancyPair(name) => {
                write!(f, "主备双网冗余对名称“{}”已存在", name)
            }
            Self::RedundancyPairNotFound(name) => {
                write!(f, "未找到主备双网冗余对“{}”", name)
            }
            Self::PresentationAlignmentOutOfTolerance {
                max_delta_ns,
                tolerance_ns,
            } => write!(
                f,
                "多流呈现时间偏差 {} 纳秒超出允许容差 {} 纳秒",
                max_delta_ns, tolerance_ns
            ),
            Self::EmptyAlignmentGroup => write!(f, "呈现时间对齐校验组不能为空"),
        }
    }
}

impl Error for AvbMilanError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId {
    pub mac_address: [u8; 6],
    pub unique_id: u16,
}

impl StreamId {
    pub fn new(mac_address: [u8; 6], unique_id: u16) -> Self {
        Self {
            mac_address,
            unique_id,
        }
    }

    pub fn to_u64(self) -> u64 {
        let mut bytes = [0u8; 8];
        bytes[0..6].copy_from_slice(&self.mac_address);
        let uid = self.unique_id.to_be_bytes();
        bytes[6] = uid[0];
        bytes[7] = uid[1];
        u64::from_be_bytes(bytes)
    }
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02X}-{:02X}-{:02X}-{:02X}-{:02X}-{:02X}:{:04X}",
            self.mac_address[0],
            self.mac_address[1],
            self.mac_address[2],
            self.mac_address[3],
            self.mac_address[4],
            self.mac_address[5],
            self.unique_id
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SrClass {
    ClassA,
    ClassB,
}

impl SrClass {
    pub fn frames_per_second(self) -> u64 {
        match self {
            Self::ClassA => CLASS_A_FPS,
            Self::ClassB => CLASS_B_FPS,
        }
    }

    pub fn observation_interval_ns(self) -> u64 {
        NS_PER_SECOND / self.frames_per_second()
    }

    pub fn max_transit_time_ns(self) -> u64 {
        match self {
            Self::ClassA => CLASS_A_MAX_TRANSIT_NS,
            Self::ClassB => CLASS_B_MAX_TRANSIT_NS,
        }
    }

    pub fn default_pcp_priority(self) -> u8 {
        match self {
            Self::ClassA => 3,
            Self::ClassB => 2,
        }
    }
}

impl fmt::Display for SrClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClassA => write!(f, "Class A (2ms / 8kHz)"),
            Self::ClassB => write!(f, "Class B (50ms / 4kHz)"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MilanSampleRate {
    Rate48k,
    Rate96k,
    Rate192k,
}

impl MilanSampleRate {
    pub fn hz(self) -> u64 {
        match self {
            Self::Rate48k => 48_000,
            Self::Rate96k => 96_000,
            Self::Rate192k => 192_000,
        }
    }

    pub fn sample_period_ns(self) -> u64 {
        NS_PER_SECOND / self.hz()
    }

    pub fn samples_per_frame(self, sr_class: SrClass) -> usize {
        (self.hz() / sr_class.frames_per_second()) as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MilanPcmFormat {
    Pcm24In32,
    Float32,
}

impl MilanPcmFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Pcm24In32 | Self::Float32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MilanAafStreamFormat {
    pub sr_class: SrClass,
    pub sample_rate: MilanSampleRate,
    pub pcm_format: MilanPcmFormat,
    pub channels: u16,
    pub max_interval_frames: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamFrameBudget {
    pub samples_per_frame: usize,
    pub avtp_header_bytes: usize,
    pub audio_payload_bytes: usize,
    pub max_frame_size_bytes: usize,
    pub l2_frame_bytes: usize,
    pub wire_frame_bytes: usize,
    pub idle_slope_bps: u64,
}

impl MilanAafStreamFormat {
    pub fn new(
        sr_class: SrClass,
        sample_rate: MilanSampleRate,
        pcm_format: MilanPcmFormat,
        channels: u16,
        max_interval_frames: u16,
    ) -> Result<Self, AvbMilanError> {
        if channels == 0 || channels > MILAN_MAX_CHANNELS_PER_STREAM {
            return Err(AvbMilanError::InvalidChannelCount(channels));
        }
        if max_interval_frames == 0 || max_interval_frames > 8 {
            return Err(AvbMilanError::InvalidMaxIntervalFrames(max_interval_frames));
        }
        let format = Self {
            sr_class,
            sample_rate,
            pcm_format,
            channels,
            max_interval_frames,
        };
        let _ = format.compute_frame_budget()?;
        Ok(format)
    }

    pub fn compute_frame_budget(self) -> Result<StreamFrameBudget, AvbMilanError> {
        let samples_per_frame = self.sample_rate.samples_per_frame(self.sr_class);
        let audio_payload_bytes = samples_per_frame
            .saturating_mul(self.channels as usize)
            .saturating_mul(self.pcm_format.bytes_per_sample());
        let max_frame_size_bytes = AVTP_AAF_HEADER_BYTES.saturating_add(audio_payload_bytes);
        if max_frame_size_bytes > MAX_ETHERNET_MTU_BYTES {
            return Err(AvbMilanError::FramePayloadExceedsMtu {
                payload_bytes: max_frame_size_bytes,
                max_mtu_bytes: MAX_ETHERNET_MTU_BYTES,
            });
        }
        let l2_frame_bytes = max_frame_size_bytes
            .saturating_add(ETHERNET_L2_VLAN_OVERHEAD_BYTES)
            .max(ETHERNET_MIN_L2_VLAN_FRAME_BYTES);
        let wire_frame_bytes = l2_frame_bytes.saturating_add(ETHERNET_L1_FRAMING_OVERHEAD_BYTES);
        let idle_slope_bps = (wire_frame_bytes as u64)
            .saturating_mul(8)
            .saturating_mul(self.sr_class.frames_per_second())
            .saturating_mul(self.max_interval_frames as u64);
        Ok(StreamFrameBudget {
            samples_per_frame,
            avtp_header_bytes: AVTP_AAF_HEADER_BYTES,
            audio_payload_bytes,
            max_frame_size_bytes,
            l2_frame_bytes,
            wire_frame_bytes,
            idle_slope_bps,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SrpFailureCode {
    InsufficientBandwidth,
    InsufficientBridgeResources,
    InsufficientBandwidthForTrafficClass,
    StreamIdInUse,
    StreamDestinationAddressInUse,
    StreamPreemptedByHigherRank,
    ReportedLatencyHasChanged,
    EgressPortNotAvbCapable,
}

impl SrpFailureCode {
    pub fn description(self) -> &'static str {
        match self {
            Self::InsufficientBandwidth => "链路总流预留带宽不足",
            Self::InsufficientBridgeResources => "网桥内部转发表或队列资源不足",
            Self::InsufficientBandwidthForTrafficClass => "指定 SR 流量等级可用配额不足",
            Self::StreamIdInUse => "流标识在当前域内冲突",
            Self::StreamDestinationAddressInUse => "目标组播地址已被占用",
            Self::StreamPreemptedByHigherRank => "流预留被更高优先级流抢占",
            Self::ReportedLatencyHasChanged => "链路累积延迟超出声明上限",
            Self::EgressPortNotAvbCapable => "出口端口不支持 AVB 协议能力",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TalkerDeclaration {
    TalkerAdvertise,
    TalkerFailed {
        failure_code: SrpFailureCode,
        bridge_id: u64,
    },
    Withdrawn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListenerDeclaration {
    ListenerNone,
    ListenerReady,
    ListenerReadyFailed,
    ListenerAskingFailed(SrpFailureCode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerEndpointState {
    pub endpoint_name: String,
    pub declaration: ListenerDeclaration,
    pub avb_capable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrpStreamRecord {
    pub stream_id: StreamId,
    pub vlan_id: u16,
    pub rank_emergency: bool,
    pub format: MilanAafStreamFormat,
    pub frame_budget: StreamFrameBudget,
    pub talker: TalkerDeclaration,
    pub listeners: BTreeMap<String, ListenerEndpointState>,
    pub reserved_bandwidth_bps: u64,
}

impl SrpStreamRecord {
    pub fn aggregate_listener_state(&self) -> ListenerDeclaration {
        let mut ready_count = 0usize;
        let mut first_failure: Option<SrpFailureCode> = None;
        for ep in self.listeners.values() {
            match ep.declaration {
                ListenerDeclaration::ListenerReady => ready_count += 1,
                ListenerDeclaration::ListenerReadyFailed => {
                    ready_count += 1;
                    if first_failure.is_none() {
                        first_failure = Some(SrpFailureCode::InsufficientBandwidth);
                    }
                }
                ListenerDeclaration::ListenerAskingFailed(code) => {
                    if first_failure.is_none() {
                        first_failure = Some(code);
                    }
                }
                ListenerDeclaration::ListenerNone => {}
            }
        }
        match (ready_count, first_failure) {
            (0, None) => ListenerDeclaration::ListenerNone,
            (r, None) if r > 0 => ListenerDeclaration::ListenerReady,
            (r, Some(_)) if r > 0 => ListenerDeclaration::ListenerReadyFailed,
            (0, Some(code)) => ListenerDeclaration::ListenerAskingFailed(code),
            _ => ListenerDeclaration::ListenerNone,
        }
    }

    pub fn is_streaming_active(&self) -> bool {
        matches!(self.talker, TalkerDeclaration::TalkerAdvertise)
            && matches!(
                self.aggregate_listener_state(),
                ListenerDeclaration::ListenerReady | ListenerDeclaration::ListenerReadyFailed
            )
            && self.reserved_bandwidth_bps > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkBandwidthBudget {
    pub link_speed_bps: u64,
    pub max_sr_percent: u8,
    pub class_a_max_percent: u8,
    pub class_b_max_percent: u8,
    pub class_a_reserved_bps: u64,
    pub class_b_reserved_bps: u64,
}

impl LinkBandwidthBudget {
    pub fn gigabit_default() -> Self {
        Self {
            link_speed_bps: 1_000_000_000,
            max_sr_percent: MAX_SR_BANDWIDTH_PERCENT,
            class_a_max_percent: 50,
            class_b_max_percent: 25,
            class_a_reserved_bps: 0,
            class_b_reserved_bps: 0,
        }
    }

    pub fn new(
        link_speed_bps: u64,
        max_sr_percent: u8,
        class_a_max_percent: u8,
        class_b_max_percent: u8,
    ) -> Result<Self, AvbMilanError> {
        if link_speed_bps == 0 {
            return Err(AvbMilanError::InvalidLinkSpeed(link_speed_bps));
        }
        if max_sr_percent == 0 || max_sr_percent > MAX_SR_BANDWIDTH_PERCENT {
            return Err(AvbMilanError::InvalidSrBandwidthPercent(max_sr_percent));
        }
        if class_a_max_percent.saturating_add(class_b_max_percent) > max_sr_percent {
            return Err(AvbMilanError::InvalidClassQuotaSplit {
                class_a_percent: class_a_max_percent,
                class_b_percent: class_b_max_percent,
                max_total_percent: max_sr_percent,
            });
        }
        Ok(Self {
            link_speed_bps,
            max_sr_percent,
            class_a_max_percent,
            class_b_max_percent,
            class_a_reserved_bps: 0,
            class_b_reserved_bps: 0,
        })
    }

    pub fn total_sr_limit_bps(&self) -> u64 {
        self.link_speed_bps / 100 * (self.max_sr_percent as u64)
    }

    pub fn class_limit_bps(&self, sr_class: SrClass) -> u64 {
        let pct = match sr_class {
            SrClass::ClassA => self.class_a_max_percent as u64,
            SrClass::ClassB => self.class_b_max_percent as u64,
        };
        self.link_speed_bps / 100 * pct
    }

    pub fn total_reserved_bps(&self) -> u64 {
        self.class_a_reserved_bps
            .saturating_add(self.class_b_reserved_bps)
    }

    pub fn available_for_class_bps(&self, sr_class: SrClass) -> u64 {
        let total_remaining = self
            .total_sr_limit_bps()
            .saturating_sub(self.total_reserved_bps());
        let class_used = match sr_class {
            SrClass::ClassA => self.class_a_reserved_bps,
            SrClass::ClassB => self.class_b_reserved_bps,
        };
        let class_remaining = self.class_limit_bps(sr_class).saturating_sub(class_used);
        total_remaining.min(class_remaining)
    }

    pub fn reserve(
        &mut self,
        stream_id: StreamId,
        sr_class: SrClass,
        bps: u64,
    ) -> Result<(), AvbMilanError> {
        let available = self.available_for_class_bps(sr_class);
        if bps > available {
            return Err(AvbMilanError::BandwidthExceeded {
                stream_id,
                sr_class,
                required_bps: bps,
                available_bps: available,
            });
        }
        match sr_class {
            SrClass::ClassA => {
                self.class_a_reserved_bps = self.class_a_reserved_bps.saturating_add(bps);
            }
            SrClass::ClassB => {
                self.class_b_reserved_bps = self.class_b_reserved_bps.saturating_add(bps);
            }
        }
        Ok(())
    }

    pub fn release(&mut self, sr_class: SrClass, bps: u64) {
        match sr_class {
            SrClass::ClassA => {
                self.class_a_reserved_bps = self.class_a_reserved_bps.saturating_sub(bps);
            }
            SrClass::ClassB => {
                self.class_b_reserved_bps = self.class_b_reserved_bps.saturating_sub(bps);
            }
        }
    }

    pub fn utilization_permille(&self) -> u32 {
        if self.link_speed_bps == 0 {
            return 0;
        }
        let scaled = (self.total_reserved_bps() as u128).saturating_mul(1000);
        (scaled / (self.link_speed_bps as u128)) as u32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresentationTimePlan {
    pub sr_class: SrClass,
    pub sample_rate: MilanSampleRate,
    pub gptp_origin_ns: u64,
    pub max_transit_time_ns: u64,
    pub talker_internal_ns: u64,
    pub listener_safety_margin_ns: u64,
    pub aligned_presentation_time_ns: u64,
    pub avtp_timestamp_u32: u32,
    pub end_to_end_latency_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationWindowStatus {
    OnTime { headroom_ns: u64 },
    Early { excess_ns: u64 },
    Late { overrun_ns: u64 },
}

impl PresentationTimePlan {
    pub fn compute(
        sr_class: SrClass,
        sample_rate: MilanSampleRate,
        gptp_origin_ns: u64,
        talker_internal_ns: u64,
        listener_safety_margin_ns: u64,
    ) -> Result<Self, AvbMilanError> {
        let max_transit_time_ns = sr_class.max_transit_time_ns();
        if talker_internal_ns > max_transit_time_ns
            || listener_safety_margin_ns > max_transit_time_ns
        {
            return Err(AvbMilanError::InvalidPresentationMargin);
        }
        let raw_target = gptp_origin_ns
            .saturating_add(max_transit_time_ns)
            .saturating_add(talker_internal_ns)
            .saturating_add(listener_safety_margin_ns);
        let period = sample_rate.sample_period_ns();
        let remainder = raw_target % period;
        let aligned_presentation_time_ns = if remainder == 0 {
            raw_target
        } else {
            raw_target.saturating_add(period - remainder)
        };
        let end_to_end_latency_ns = aligned_presentation_time_ns.saturating_sub(gptp_origin_ns);
        let avtp_timestamp_u32 = (aligned_presentation_time_ns & 0xFFFF_FFFF) as u32;
        Ok(Self {
            sr_class,
            sample_rate,
            gptp_origin_ns,
            max_transit_time_ns,
            talker_internal_ns,
            listener_safety_margin_ns,
            aligned_presentation_time_ns,
            avtp_timestamp_u32,
            end_to_end_latency_ns,
        })
    }

    pub fn evaluate_arrival(&self, arrival_time_ns: u64) -> PresentationWindowStatus {
        if arrival_time_ns > self.aligned_presentation_time_ns {
            return PresentationWindowStatus::Late {
                overrun_ns: arrival_time_ns - self.aligned_presentation_time_ns,
            };
        }
        let earliest_expected = self
            .aligned_presentation_time_ns
            .saturating_sub(self.max_transit_time_ns)
            .saturating_sub(self.listener_safety_margin_ns);
        if arrival_time_ns < earliest_expected {
            return PresentationWindowStatus::Early {
                excess_ns: earliest_expected - arrival_time_ns,
            };
        }
        PresentationWindowStatus::OnTime {
            headroom_ns: self.aligned_presentation_time_ns - arrival_time_ns,
        }
    }
}

pub fn verify_multi_stream_presentation_alignment(
    plans: &[PresentationTimePlan],
    tolerance_ns: u64,
) -> Result<u64, AvbMilanError> {
    if plans.is_empty() {
        return Err(AvbMilanError::EmptyAlignmentGroup);
    }
    let mut min_pt = u64::MAX;
    let mut max_pt = 0u64;
    for plan in plans {
        if plan.aligned_presentation_time_ns < min_pt {
            min_pt = plan.aligned_presentation_time_ns;
        }
        if plan.aligned_presentation_time_ns > max_pt {
            max_pt = plan.aligned_presentation_time_ns;
        }
    }
    let max_delta_ns = max_pt.saturating_sub(min_pt);
    if max_delta_ns > tolerance_ns {
        return Err(AvbMilanError::PresentationAlignmentOutOfTolerance {
            max_delta_ns,
            tolerance_ns,
        });
    }
    Ok(max_delta_ns)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedundancyPath {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathHealthState {
    Healthy,
    Degraded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathTelemetry {
    pub received_packets: u64,
    pub missing_packets: u64,
    pub consecutive_losses: u32,
    pub consecutive_healthy: u32,
    pub late_packets: u64,
    pub health: PathHealthState,
}

impl PathTelemetry {
    fn new() -> Self {
        Self {
            received_packets: 0,
            missing_packets: 0,
            consecutive_losses: 0,
            consecutive_healthy: 0,
            late_packets: 0,
            health: PathHealthState::Healthy,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedundancyPacketOutcome {
    AcceptedActivePath(RedundancyPath),
    DuplicateDropped(RedundancyPath),
    SeamlessFailoverHit {
        recovered_by: RedundancyPath,
        active_switched: bool,
    },
    RejectedLatePacket(RedundancyPath),
    DualPathUnderrun {
        lost_sequence: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeamlessRedundancyPair {
    pub pair_name: String,
    pub primary_stream_id: StreamId,
    pub secondary_stream_id: StreamId,
    pub format: MilanAafStreamFormat,
    pub active_path: RedundancyPath,
    pub failover_loss_threshold: u32,
    pub switchback_healthy_threshold: u32,
    pub primary_telemetry: PathTelemetry,
    pub secondary_telemetry: PathTelemetry,
    pub delivered_sequences: BTreeSet<u8>,
    pub last_delivered_seq: Option<u8>,
    pub seamless_failover_packets: u64,
    pub active_path_switch_count: u64,
    pub duplicate_packets_dropped: u64,
    pub dual_path_underrun_count: u64,
}

impl SeamlessRedundancyPair {
    pub fn new(
        pair_name: String,
        primary_stream: &SrpStreamRecord,
        secondary_stream: &SrpStreamRecord,
        failover_loss_threshold: u32,
        switchback_healthy_threshold: u32,
    ) -> Result<Self, AvbMilanError> {
        if pair_name.trim().is_empty() {
            return Err(AvbMilanError::RedundancyPairMismatch(
                "冗余对名称不能为空".to_string(),
            ));
        }
        if primary_stream.stream_id == secondary_stream.stream_id {
            return Err(AvbMilanError::RedundancyPairMismatch(
                "主网流与备网流不能使用相同的流标识".to_string(),
            ));
        }
        if primary_stream.format != secondary_stream.format {
            return Err(AvbMilanError::RedundancyPairMismatch(
                "主网流与备网流的音频格式、采样率或 SR 等级不一致".to_string(),
            ));
        }
        if primary_stream.vlan_id == secondary_stream.vlan_id {
            return Err(AvbMilanError::RedundancyPairMismatch(
                "主网流与备网流必须隔离在不同 VLAN 上以确保双网物理冗余".to_string(),
            ));
        }
        if failover_loss_threshold == 0 || switchback_healthy_threshold == 0 {
            return Err(AvbMilanError::RedundancyPairMismatch(
                "主备切换丢包阈值与回切稳定阈值均必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            pair_name,
            primary_stream_id: primary_stream.stream_id,
            secondary_stream_id: secondary_stream.stream_id,
            format: primary_stream.format,
            active_path: RedundancyPath::Primary,
            failover_loss_threshold,
            switchback_healthy_threshold,
            primary_telemetry: PathTelemetry::new(),
            secondary_telemetry: PathTelemetry::new(),
            delivered_sequences: BTreeSet::new(),
            last_delivered_seq: None,
            seamless_failover_packets: 0,
            active_path_switch_count: 0,
            duplicate_packets_dropped: 0,
            dual_path_underrun_count: 0,
        })
    }

    pub fn ingest_packet(
        &mut self,
        path: RedundancyPath,
        sequence_num: u8,
        window_status: PresentationWindowStatus,
    ) -> RedundancyPacketOutcome {
        if matches!(window_status, PresentationWindowStatus::Late { .. }) {
            let tel = self.telemetry_mut(path);
            tel.late_packets = tel.late_packets.saturating_add(1);
            tel.consecutive_losses = tel.consecutive_losses.saturating_add(1);
            tel.consecutive_healthy = 0;
            self.refresh_path_health(path);
            return RedundancyPacketOutcome::RejectedLatePacket(path);
        }

        let tel = self.telemetry_mut(path);
        tel.received_packets = tel.received_packets.saturating_add(1);
        tel.consecutive_losses = 0;
        tel.consecutive_healthy = tel.consecutive_healthy.saturating_add(1);
        self.refresh_path_health(path);

        if self.delivered_sequences.contains(&sequence_num) {
            self.duplicate_packets_dropped = self.duplicate_packets_dropped.saturating_add(1);
            self.maybe_switchback_to_primary();
            return RedundancyPacketOutcome::DuplicateDropped(path);
        }

        self.record_delivered(sequence_num);

        if path == self.active_path {
            self.maybe_switchback_to_primary();
            RedundancyPacketOutcome::AcceptedActivePath(path)
        } else {
            let missed_path = self.active_path;
            let missed_tel = self.telemetry_mut(missed_path);
            missed_tel.missing_packets = missed_tel.missing_packets.saturating_add(1);
            missed_tel.consecutive_losses = missed_tel.consecutive_losses.saturating_add(1);
            missed_tel.consecutive_healthy = 0;
            let should_switch = missed_tel.consecutive_losses >= self.failover_loss_threshold;
            self.refresh_path_health(missed_path);

            self.seamless_failover_packets = self.seamless_failover_packets.saturating_add(1);
            let mut active_switched = false;
            if should_switch {
                self.active_path = path;
                self.active_path_switch_count = self.active_path_switch_count.saturating_add(1);
                active_switched = true;
            }
            RedundancyPacketOutcome::SeamlessFailoverHit {
                recovered_by: path,
                active_switched,
            }
        }
    }

    pub fn report_dual_path_loss(&mut self, lost_sequence: u8) -> RedundancyPacketOutcome {
        for path in [RedundancyPath::Primary, RedundancyPath::Secondary] {
            let tel = self.telemetry_mut(path);
            tel.missing_packets = tel.missing_packets.saturating_add(1);
            tel.consecutive_losses = tel.consecutive_losses.saturating_add(1);
            tel.consecutive_healthy = 0;
            self.refresh_path_health(path);
        }
        self.dual_path_underrun_count = self.dual_path_underrun_count.saturating_add(1);
        RedundancyPacketOutcome::DualPathUnderrun { lost_sequence }
    }

    fn telemetry_mut(&mut self, path: RedundancyPath) -> &mut PathTelemetry {
        match path {
            RedundancyPath::Primary => &mut self.primary_telemetry,
            RedundancyPath::Secondary => &mut self.secondary_telemetry,
        }
    }

    fn refresh_path_health(&mut self, path: RedundancyPath) {
        let threshold = self.failover_loss_threshold;
        let tel = self.telemetry_mut(path);
        tel.health = if tel.consecutive_losses >= threshold {
            PathHealthState::Failed
        } else if tel.consecutive_losses > 0 {
            PathHealthState::Degraded
        } else {
            PathHealthState::Healthy
        };
    }

    fn maybe_switchback_to_primary(&mut self) {
        if self.active_path == RedundancyPath::Secondary
            && self.primary_telemetry.health == PathHealthState::Healthy
            && self.primary_telemetry.consecutive_healthy >= self.switchback_healthy_threshold
        {
            self.active_path = RedundancyPath::Primary;
            self.active_path_switch_count = self.active_path_switch_count.saturating_add(1);
        }
    }

    fn record_delivered(&mut self, sequence_num: u8) {
        if self.delivered_sequences.len() >= 128 {
            let stale_seq = sequence_num.wrapping_sub(128);
            self.delivered_sequences.remove(&stale_seq);
        }
        self.delivered_sequences.insert(sequence_num);
        self.last_delivered_seq = Some(sequence_num);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvbMilanDiagnosticReport {
    pub link_speed_bps: u64,
    pub total_reserved_bps: u64,
    pub total_sr_limit_bps: u64,
    pub utilization_permille: u32,
    pub class_a_reserved_bps: u64,
    pub class_b_reserved_bps: u64,
    pub total_streams: usize,
    pub active_streams: usize,
    pub failed_streams: usize,
    pub srp_failure_histogram: BTreeMap<SrpFailureCode, usize>,
    pub redundancy_pair_count: usize,
    pub total_seamless_failover_packets: u64,
    pub total_active_path_switches: u64,
    pub total_dual_path_underruns: u64,
    pub warnings: Vec<String>,
}

impl AvbMilanDiagnosticReport {
    pub fn render_summary(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "AVB/Milan 链路诊断：速率 {} bps，已预留 {} bps / 上限 {} bps（总占比 {}.{}%）",
            self.link_speed_bps,
            self.total_reserved_bps,
            self.total_sr_limit_bps,
            self.utilization_permille / 10,
            self.utilization_permille % 10
        ));
        lines.push(format!(
            "分等级预留：Class A {} bps，Class B {} bps",
            self.class_a_reserved_bps, self.class_b_reserved_bps
        ));
        lines.push(format!(
            "SRP 流状态：总计 {} 条，活跃 {} 条，异常/失败 {} 条",
            self.total_streams, self.active_streams, self.failed_streams
        ));
        lines.push(format!(
            "主备双网冗余：{} 对，无缝补包 {} 帧，主备切换 {} 次，双网断流 {} 次",
            self.redundancy_pair_count,
            self.total_seamless_failover_packets,
            self.total_active_path_switches,
            self.total_dual_path_underruns
        ));
        if self.warnings.is_empty() {
            lines.push("告警状态：无告警".to_string());
        } else {
            for warning in &self.warnings {
                lines.push(format!("告警：{}", warning));
            }
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone)]
pub struct AvbMilanSrpDomain {
    pub bandwidth_budget: LinkBandwidthBudget,
    pub streams: BTreeMap<StreamId, SrpStreamRecord>,
    pub redundancy_pairs: BTreeMap<String, SeamlessRedundancyPair>,
}

impl AvbMilanSrpDomain {
    pub fn new(bandwidth_budget: LinkBandwidthBudget) -> Self {
        Self {
            bandwidth_budget,
            streams: BTreeMap::new(),
            redundancy_pairs: BTreeMap::new(),
        }
    }

    pub fn advertise_talker_stream(
        &mut self,
        stream_id: StreamId,
        vlan_id: u16,
        rank_emergency: bool,
        format: MilanAafStreamFormat,
    ) -> Result<StreamFrameBudget, AvbMilanError> {
        if vlan_id == 0 || vlan_id > 4094 {
            return Err(AvbMilanError::InvalidVlanId(vlan_id));
        }
        if self.streams.contains_key(&stream_id) {
            return Err(AvbMilanError::DuplicateStreamId(stream_id));
        }
        let frame_budget = format.compute_frame_budget()?;
        let record = SrpStreamRecord {
            stream_id,
            vlan_id,
            rank_emergency,
            format,
            frame_budget,
            talker: TalkerDeclaration::TalkerAdvertise,
            listeners: BTreeMap::new(),
            reserved_bandwidth_bps: 0,
        };
        self.streams.insert(stream_id, record);
        Ok(frame_budget)
    }

    pub fn register_listener(
        &mut self,
        stream_id: StreamId,
        endpoint_name: &str,
        avb_capable: bool,
    ) -> Result<ListenerDeclaration, AvbMilanError> {
        if endpoint_name.trim().is_empty() {
            return Err(AvbMilanError::EmptyEndpointName);
        }
        let record = self
            .streams
            .get_mut(&stream_id)
            .ok_or(AvbMilanError::StreamNotFound(stream_id))?;

        if !matches!(record.talker, TalkerDeclaration::TalkerAdvertise) {
            return Err(AvbMilanError::TalkerNotAdvertising(stream_id));
        }

        if !avb_capable {
            let decl =
                ListenerDeclaration::ListenerAskingFailed(SrpFailureCode::EgressPortNotAvbCapable);
            record.listeners.insert(
                endpoint_name.to_string(),
                ListenerEndpointState {
                    endpoint_name: endpoint_name.to_string(),
                    declaration: decl,
                    avb_capable: false,
                },
            );
            return Ok(record.aggregate_listener_state());
        }

        let need_new_reservation = record.reserved_bandwidth_bps == 0;
        if need_new_reservation {
            let required_bps = record.frame_budget.idle_slope_bps;
            if let Err(err) =
                self.bandwidth_budget
                    .reserve(stream_id, record.format.sr_class, required_bps)
            {
                let code = match self
                    .bandwidth_budget
                    .total_sr_limit_bps()
                    .saturating_sub(self.bandwidth_budget.total_reserved_bps())
                    < required_bps
                {
                    true => SrpFailureCode::InsufficientBandwidth,
                    false => SrpFailureCode::InsufficientBandwidthForTrafficClass,
                };
                record.listeners.insert(
                    endpoint_name.to_string(),
                    ListenerEndpointState {
                        endpoint_name: endpoint_name.to_string(),
                        declaration: ListenerDeclaration::ListenerAskingFailed(code),
                        avb_capable: true,
                    },
                );
                return Err(err);
            }
            record.reserved_bandwidth_bps = required_bps;
        }

        record.listeners.insert(
            endpoint_name.to_string(),
            ListenerEndpointState {
                endpoint_name: endpoint_name.to_string(),
                declaration: ListenerDeclaration::ListenerReady,
                avb_capable: true,
            },
        );
        Ok(record.aggregate_listener_state())
    }

    pub fn withdraw_listener(
        &mut self,
        stream_id: StreamId,
        endpoint_name: &str,
    ) -> Result<ListenerDeclaration, AvbMilanError> {
        let record = self
            .streams
            .get_mut(&stream_id)
            .ok_or(AvbMilanError::StreamNotFound(stream_id))?;
        record.listeners.remove(endpoint_name);
        let agg = record.aggregate_listener_state();
        if !matches!(
            agg,
            ListenerDeclaration::ListenerReady | ListenerDeclaration::ListenerReadyFailed
        ) && record.reserved_bandwidth_bps > 0
        {
            self.bandwidth_budget
                .release(record.format.sr_class, record.reserved_bandwidth_bps);
            record.reserved_bandwidth_bps = 0;
        }
        Ok(agg)
    }

    pub fn mark_talker_failed(
        &mut self,
        stream_id: StreamId,
        failure_code: SrpFailureCode,
        bridge_id: u64,
    ) -> Result<(), AvbMilanError> {
        let record = self
            .streams
            .get_mut(&stream_id)
            .ok_or(AvbMilanError::StreamNotFound(stream_id))?;
        record.talker = TalkerDeclaration::TalkerFailed {
            failure_code,
            bridge_id,
        };
        if record.reserved_bandwidth_bps > 0 {
            self.bandwidth_budget
                .release(record.format.sr_class, record.reserved_bandwidth_bps);
            record.reserved_bandwidth_bps = 0;
        }
        Ok(())
    }

    pub fn withdraw_talker(&mut self, stream_id: StreamId) -> Result<(), AvbMilanError> {
        let record = self
            .streams
            .get_mut(&stream_id)
            .ok_or(AvbMilanError::StreamNotFound(stream_id))?;
        record.talker = TalkerDeclaration::Withdrawn;
        if record.reserved_bandwidth_bps > 0 {
            self.bandwidth_budget
                .release(record.format.sr_class, record.reserved_bandwidth_bps);
            record.reserved_bandwidth_bps = 0;
        }
        Ok(())
    }

    pub fn create_redundancy_pair(
        &mut self,
        pair_name: &str,
        primary_stream_id: StreamId,
        secondary_stream_id: StreamId,
        failover_loss_threshold: u32,
        switchback_healthy_threshold: u32,
    ) -> Result<(), AvbMilanError> {
        if self.redundancy_pairs.contains_key(pair_name) {
            return Err(AvbMilanError::DuplicateRedundancyPair(
                pair_name.to_string(),
            ));
        }
        let primary = self
            .streams
            .get(&primary_stream_id)
            .ok_or(AvbMilanError::StreamNotFound(primary_stream_id))?;
        let secondary = self
            .streams
            .get(&secondary_stream_id)
            .ok_or(AvbMilanError::StreamNotFound(secondary_stream_id))?;
        let pair = SeamlessRedundancyPair::new(
            pair_name.to_string(),
            primary,
            secondary,
            failover_loss_threshold,
            switchback_healthy_threshold,
        )?;
        self.redundancy_pairs.insert(pair_name.to_string(), pair);
        Ok(())
    }

    pub fn redundancy_pair_mut(
        &mut self,
        pair_name: &str,
    ) -> Result<&mut SeamlessRedundancyPair, AvbMilanError> {
        self.redundancy_pairs
            .get_mut(pair_name)
            .ok_or_else(|| AvbMilanError::RedundancyPairNotFound(pair_name.to_string()))
    }

    pub fn build_diagnostic_report(&self) -> AvbMilanDiagnosticReport {
        let mut active_streams = 0usize;
        let mut failed_streams = 0usize;
        let mut srp_failure_histogram: BTreeMap<SrpFailureCode, usize> = BTreeMap::new();
        let mut warnings = Vec::new();

        for record in self.streams.values() {
            if record.is_streaming_active() {
                active_streams += 1;
            }
            if let TalkerDeclaration::TalkerFailed {
                failure_code,
                bridge_id,
            } = record.talker
            {
                failed_streams += 1;
                *srp_failure_histogram.entry(failure_code).or_insert(0) += 1;
                warnings.push(format!(
                    "流 {} 声明失败（网桥 {:016X}）：{}",
                    record.stream_id,
                    bridge_id,
                    failure_code.description()
                ));
            }
            for ep in record.listeners.values() {
                if let ListenerDeclaration::ListenerAskingFailed(code) = ep.declaration {
                    *srp_failure_histogram.entry(code).or_insert(0) += 1;
                    if !record.is_streaming_active() {
                        failed_streams += 1;
                    }
                    warnings.push(format!(
                        "流 {} 监听端点“{}”预留失败：{}",
                        record.stream_id,
                        ep.endpoint_name,
                        code.description()
                    ));
                }
            }
        }

        let mut total_seamless_failover_packets = 0u64;
        let mut total_active_path_switches = 0u64;
        let mut total_dual_path_underruns = 0u64;

        for pair in self.redundancy_pairs.values() {
            total_seamless_failover_packets =
                total_seamless_failover_packets.saturating_add(pair.seamless_failover_packets);
            total_active_path_switches =
                total_active_path_switches.saturating_add(pair.active_path_switch_count);
            total_dual_path_underruns =
                total_dual_path_underruns.saturating_add(pair.dual_path_underrun_count);
            if pair.primary_telemetry.health != PathHealthState::Healthy {
                warnings.push(format!(
                    "冗余对“{}”主网链路处于降级或故障状态（当前活动链路：{:?}）",
                    pair.pair_name, pair.active_path
                ));
            }
            if pair.dual_path_underrun_count > 0 {
                warnings.push(format!(
                    "冗余对“{}”发生 {} 次主备双网同时丢包断流",
                    pair.pair_name, pair.dual_path_underrun_count
                ));
            }
        }

        if self.bandwidth_budget.utilization_permille() >= 650 {
            warnings.push(format!(
                "AVB 流预留总带宽利用率达到 {}.{}%，接近 75% 规范红线",
                self.bandwidth_budget.utilization_permille() / 10,
                self.bandwidth_budget.utilization_permille() % 10
            ));
        }

        AvbMilanDiagnosticReport {
            link_speed_bps: self.bandwidth_budget.link_speed_bps,
            total_reserved_bps: self.bandwidth_budget.total_reserved_bps(),
            total_sr_limit_bps: self.bandwidth_budget.total_sr_limit_bps(),
            utilization_permille: self.bandwidth_budget.utilization_permille(),
            class_a_reserved_bps: self.bandwidth_budget.class_a_reserved_bps,
            class_b_reserved_bps: self.bandwidth_budget.class_b_reserved_bps,
            total_streams: self.streams.len(),
            active_streams,
            failed_streams,
            srp_failure_histogram,
            redundancy_pair_count: self.redundancy_pairs.len(),
            total_seamless_failover_packets,
            total_active_path_switches,
            total_dual_path_underruns,
            warnings,
        }
    }
}

#[cfg(test)]
mod tests;
