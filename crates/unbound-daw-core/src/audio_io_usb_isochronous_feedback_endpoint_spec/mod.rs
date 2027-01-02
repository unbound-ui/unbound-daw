use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const Q16_ONE: u64 = 1u64 << 16;
const Q14_ONE: u64 = 1u64 << 14;
const HS_UF_PER_SEC: u64 = 8_000;
const FS_FRAMES_PER_SEC: u64 = 1_000;
const UF_NS: u64 = 125_000;
const FS_NS: u64 = 1_000_000;
const MAX_CH: u16 = 64;
const MAX_PPM: u32 = 5_000;
const MAX_LOG: usize = 128;
const MAX_ALERTS: usize = 256;
const MAX_IMP_WIN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedbackError {
    InvalidStreamId(u16),
    InvalidEndpoint { ep_num: u8, interval: u8 },
    UnsupportedSampleRate(u32),
    InvalidConfig(String),
    ZeroFeedbackValue,
    FeedbackOutOfRange { raw_q16: u32, deviation_ppm: i64 },
    ByteLengthMismatch { expected: usize, actual: usize },
    InvalidFifoConfig(String),
    InvalidHysteresis(String),
    InvalidJitterThresholds { warn_ns: u64, critical_ns: u64 },
    DuplicateStreamId(u16),
    StreamNotFound(u16),
    ArithmeticOverflow(&'static str),
    EmptyScheduleWindow,
}

impl fmt::Display for FeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStreamId(r) => write!(f, "无效流标识：{}", r),
            Self::InvalidEndpoint { ep_num, interval } => {
                write!(f, "无效端点：ep={}，bInterval={}", ep_num, interval)
            }
            Self::UnsupportedSampleRate(hz) => write!(f, "不支持的采样率：{} Hz", hz),
            Self::InvalidConfig(m) => write!(f, "配置无效：{}", m),
            Self::ZeroFeedbackValue => write!(f, "反馈值为零，无法调度"),
            Self::FeedbackOutOfRange {
                raw_q16,
                deviation_ppm,
            } => write!(f, "反馈值 {} 超限（{} ppm）", raw_q16, deviation_ppm),
            Self::ByteLengthMismatch { expected, actual } => {
                write!(f, "字节长度不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::InvalidFifoConfig(m) => write!(f, "FIFO 参数非法：{}", m),
            Self::InvalidHysteresis(m) => write!(f, "迟滞参数非法：{}", m),
            Self::InvalidJitterThresholds {
                warn_ns,
                critical_ns,
            } => write!(f, "抖动阈值非法：{} >= {}", warn_ns, critical_ns),
            Self::DuplicateStreamId(id) => write!(f, "流标识 {} 已存在", id),
            Self::StreamNotFound(id) => write!(f, "未找到流标识 {}", id),
            Self::ArithmeticOverflow(c) => write!(f, "定点运算溢出：{}", c),
            Self::EmptyScheduleWindow => write!(f, "调度窗口微帧数须大于 0"),
        }
    }
}

impl Error for FeedbackError {}

pub type FeedbackResult<T> = Result<T, FeedbackError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UacVersion {
    Uac2,
    Uac3,
}

impl UacVersion {
    pub fn display_name(self) -> &'static str {
        if matches!(self, Self::Uac2) {
            "UAC 2.0"
        } else {
            "UAC 3.0"
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UsbBusSpeed {
    FullSpeed,
    HighSpeed,
    SuperSpeed,
}

impl UsbBusSpeed {
    pub fn frames_per_second(self) -> u64 {
        if matches!(self, Self::FullSpeed) {
            FS_FRAMES_PER_SEC
        } else {
            HS_UF_PER_SEC
        }
    }
    pub fn nominal_interval_ns(self) -> u64 {
        if matches!(self, Self::FullSpeed) {
            FS_NS
        } else {
            UF_NS
        }
    }
    pub fn feedback_wire_bytes(self) -> usize {
        if matches!(self, Self::FullSpeed) {
            3
        } else {
            4
        }
    }
    pub fn display_name(self) -> &'static str {
        match self {
            Self::FullSpeed => "全速(1ms)",
            Self::HighSpeed => "高速(125us)",
            Self::SuperSpeed => "超高速(125us)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncMode {
    Asynchronous,
    Adaptive,
    Synchronous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackMode {
    ExplicitEndpoint,
    ImplicitFeedback,
    HoldoverFreeRun,
}

impl FeedbackMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ExplicitEndpoint => "显式反馈端点",
            Self::ImplicitFeedback => "隐式反馈(IN流)",
            Self::HoldoverFreeRun => "保持自由振荡",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EndpointDirection {
    HostToDeviceOut,
    DeviceToHostIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    Pcm16,
    Pcm24Packed,
    Pcm24In32,
    Pcm32,
    Float32,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> u32 {
        match self {
            Self::Pcm16 => 2,
            Self::Pcm24Packed => 3,
            _ => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId(u16);

impl StreamId {
    pub fn new(raw: u16) -> FeedbackResult<Self> {
        if raw == 0 {
            Err(FeedbackError::InvalidStreamId(raw))
        } else {
            Ok(Self(raw))
        }
    }
    pub fn get(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EndpointAddress {
    ep_num: u8,
    direction: EndpointDirection,
    b_interval: u8,
}

impl EndpointAddress {
    pub fn new(
        ep_num: u8,
        direction: EndpointDirection,
        b_interval: u8,
        speed: UsbBusSpeed,
    ) -> FeedbackResult<Self> {
        let ok = if matches!(speed, UsbBusSpeed::FullSpeed) {
            b_interval == 1
        } else {
            (1..=4).contains(&b_interval)
        };
        if ep_num == 0 || ep_num > 15 || !ok {
            return Err(FeedbackError::InvalidEndpoint {
                ep_num,
                interval: b_interval,
            });
        }
        Ok(Self {
            ep_num,
            direction,
            b_interval,
        })
    }
    pub fn endpoint_number(self) -> u8 {
        self.ep_num
    }
    pub fn direction(self) -> EndpointDirection {
        self.direction
    }
    pub fn b_interval(self) -> u8 {
        self.b_interval
    }
    pub fn encoded_address(self) -> u8 {
        u8::from(matches!(self.direction, EndpointDirection::DeviceToHostIn)) * 0x80 | self.ep_num
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioStreamConfig {
    pub stream_id: StreamId,
    pub uac_version: UacVersion,
    pub bus_speed: UsbBusSpeed,
    pub sync_mode: SyncMode,
    pub nominal_sample_rate_hz: u32,
    pub channels: u16,
    pub sample_format: SampleFormat,
    pub max_packet_bytes: u32,
    pub b_refresh: u8,
    pub data_endpoint: EndpointAddress,
    pub explicit_feedback_endpoint: Option<EndpointAddress>,
    pub implicit_feedback_endpoint: Option<EndpointAddress>,
    pub max_deviation_ppm: u32,
    pub preferred_mode: FeedbackMode,
}

impl AudioStreamConfig {
    pub fn validate(&self) -> FeedbackResult<()> {
        if !matches!(
            self.nominal_sample_rate_hz,
            44_100
                | 48_000
                | 88_200
                | 96_000
                | 176_400
                | 192_000
                | 352_800
                | 384_000
                | 705_600
                | 768_000
        ) {
            return Err(FeedbackError::UnsupportedSampleRate(
                self.nominal_sample_rate_hz,
            ));
        }
        if self.channels == 0
            || self.channels > MAX_CH
            || !(1..=9).contains(&self.b_refresh)
            || self.max_deviation_ppm == 0
            || self.max_deviation_ppm > MAX_PPM
        {
            return Err(FeedbackError::InvalidConfig(
                "声道/刷新指数/频偏上限越界".to_string(),
            ));
        }
        if matches!(self.sync_mode, SyncMode::Synchronous) {
            return Err(FeedbackError::InvalidConfig(
                "仅支持异步或自适应模式".to_string(),
            ));
        }
        let min_bytes = self
            .nominal_feedback_q16()?
            .ceil_samples()
            .saturating_add(1)
            .checked_mul(self.bytes_per_frame())
            .ok_or(FeedbackError::ArithmeticOverflow("最小包长"))?;
        if self.max_packet_bytes < min_bytes {
            return Err(FeedbackError::InvalidConfig(format!(
                "最大包字节 {} < {}",
                self.max_packet_bytes, min_bytes
            )));
        }
        if self
            .explicit_feedback_endpoint
            .is_some_and(|e| e.direction() != EndpointDirection::DeviceToHostIn)
            || self
                .implicit_feedback_endpoint
                .is_some_and(|e| e.direction() != EndpointDirection::DeviceToHostIn)
        {
            return Err(FeedbackError::InvalidConfig(
                "反馈端点方向须为 IN".to_string(),
            ));
        }
        if self.explicit_feedback_endpoint.is_none()
            && self.implicit_feedback_endpoint.is_none()
            && self.preferred_mode != FeedbackMode::HoldoverFreeRun
        {
            return Err(FeedbackError::InvalidConfig(
                "至少需配置一个反馈端点".to_string(),
            ));
        }
        Ok(())
    }
    pub fn bytes_per_frame(&self) -> u32 {
        u32::from(self.channels) * self.sample_format.bytes_per_sample()
    }
    pub fn refresh_interval_microframes(&self) -> u64 {
        1u64 << self.b_refresh
    }
    pub fn nominal_feedback_q16(&self) -> FeedbackResult<FeedbackValueQ16_16> {
        FeedbackValueQ16_16::from_sample_rate_hz(self.nominal_sample_rate_hz, self.bus_speed)
    }
    pub fn allowed_feedback_bounds(
        &self,
    ) -> FeedbackResult<(FeedbackValueQ16_16, FeedbackValueQ16_16)> {
        let nom = self.nominal_feedback_q16()?;
        let ppm = i64::from(self.max_deviation_ppm);
        Ok((nom.apply_ppm_offset(-ppm)?, nom.apply_ppm_offset(ppm)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FeedbackValueQ16_16 {
    raw: u32,
}

impl FeedbackValueQ16_16 {
    pub fn from_raw(raw: u32) -> FeedbackResult<Self> {
        if raw == 0 {
            Err(FeedbackError::ZeroFeedbackValue)
        } else {
            Ok(Self { raw })
        }
    }
    pub fn raw(self) -> u32 {
        self.raw
    }
    pub fn integer_part(self) -> u32 {
        self.raw >> 16
    }
    pub fn fractional_part(self) -> u32 {
        self.raw & 0xFFFF
    }
    pub fn ceil_samples(self) -> u32 {
        self.integer_part()
            .saturating_add(u32::from(self.fractional_part() != 0))
    }
    pub fn from_sample_rate_hz(rate_hz: u32, speed: UsbBusSpeed) -> FeedbackResult<Self> {
        if rate_hz == 0 {
            return Err(FeedbackError::ZeroFeedbackValue);
        }
        let fps = u128::from(speed.frames_per_second());
        let num = u128::from(rate_hz)
            .checked_mul(u128::from(Q16_ONE))
            .ok_or(FeedbackError::ArithmeticOverflow("采样率转Q16.16"))?;
        Self::from_raw(
            u32::try_from((num + fps / 2) / fps)
                .map_err(|_| FeedbackError::ArithmeticOverflow("Q16.16越界"))?,
        )
    }
    pub fn to_sample_rate_hz(self, speed: UsbBusSpeed) -> FeedbackResult<u64> {
        let p = u128::from(self.raw)
            .checked_mul(u128::from(speed.frames_per_second()))
            .ok_or(FeedbackError::ArithmeticOverflow("反算采样率"))?;
        u64::try_from((p + u128::from(Q16_ONE) / 2) / u128::from(Q16_ONE))
            .map_err(|_| FeedbackError::ArithmeticOverflow("采样率越界"))
    }
    pub fn from_le_bytes_uac23(bytes: &[u8]) -> FeedbackResult<Self> {
        if bytes.len() != 4 {
            return Err(FeedbackError::ByteLengthMismatch {
                expected: 4,
                actual: bytes.len(),
            });
        }
        Self::from_raw(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
    pub fn to_le_bytes_uac23(self) -> [u8; 4] {
        self.raw.to_le_bytes()
    }
    pub fn from_le_bytes_fs_q10_14(bytes: &[u8]) -> FeedbackResult<Self> {
        if bytes.len() != 3 {
            return Err(FeedbackError::ByteLengthMismatch {
                expected: 3,
                actual: bytes.len(),
            });
        }
        let q = u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16);
        if q == 0 {
            return Err(FeedbackError::ZeroFeedbackValue);
        }
        Self::from_raw(
            u32::try_from(u64::from(q) * (Q16_ONE / Q14_ONE))
                .map_err(|_| FeedbackError::ArithmeticOverflow("Q10.14越界"))?,
        )
    }
    pub fn to_le_bytes_fs_q10_14(self) -> [u8; 3] {
        let q = ((u64::from(self.raw) + 2) >> 2).min(u64::from(u32::MAX)) as u32;
        [
            (q & 0xFF) as u8,
            ((q >> 8) & 0xFF) as u8,
            ((q >> 16) & 0xFF) as u8,
        ]
    }
    pub fn deviation_ppm(self, nom: Self) -> i64 {
        (((i128::from(self.raw) - i128::from(nom.raw)) * 1_000_000) / i128::from(nom.raw.max(1)))
            as i64
    }
    pub fn apply_ppm_offset(self, ppm: i64) -> FeedbackResult<Self> {
        let f = 1_000_000i128 + i128::from(ppm);
        if f <= 0 {
            return Err(FeedbackError::ZeroFeedbackValue);
        }
        Self::from_raw(
            u32::try_from((i128::from(self.raw) * f + 500_000) / 1_000_000)
                .map_err(|_| FeedbackError::ArithmeticOverflow("ppm偏移"))?,
        )
    }
    pub fn validate_against_nominal(self, nom: Self, max_ppm: u32) -> FeedbackResult<i64> {
        let (lo, hi, dev) = (
            nom.apply_ppm_offset(-i64::from(max_ppm))?,
            nom.apply_ppm_offset(i64::from(max_ppm))?,
            self.deviation_ppm(nom),
        );
        if self.raw < lo.raw || self.raw > hi.raw {
            return Err(FeedbackError::FeedbackOutOfRange {
                raw_q16: self.raw,
                deviation_ppm: dev,
            });
        }
        Ok(dev)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackPacketQuality {
    Nominal,
    SlightDrift,
    OutOfSpecRejected,
    StepJumpRejected,
    BusErrorCorrupted,
}

impl FeedbackPacketQuality {
    pub fn is_acceptable(self) -> bool {
        matches!(self, Self::Nominal | Self::SlightDrift)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsedFeedbackReport {
    pub value: FeedbackValueQ16_16,
    pub quality: FeedbackPacketQuality,
    pub deviation_ppm: i64,
    pub step_delta_ppm: i64,
    pub estimated_rate_hz: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledPacket {
    pub microframe_index: u64,
    pub timestamp_ns: u64,
    pub sample_count: u32,
    pub byte_count: u32,
    pub sample_delta_from_base: i32,
    pub residual_q16: u32,
    pub mode: FeedbackMode,
    pub clamped_to_max_packet: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduleBatchSummary {
    pub packet_count: usize,
    pub total_samples: u64,
    pub total_bytes: u64,
    pub min_samples_per_packet: u32,
    pub max_samples_per_packet: u32,
    pub nominal_plus_one_count: usize,
    pub nominal_minus_one_count: usize,
    pub effective_rate_hz: u64,
    pub final_residual_q16: u32,
    pub clamped_packet_count: usize,
}

#[derive(Debug, Clone)]
pub struct MicroframeScheduler {
    bus_speed: UsbBusSpeed,
    bytes_per_frame: u32,
    max_packet_bytes: u32,
    base_integer_samples: u32,
    active_feedback: FeedbackValueQ16_16,
    accumulator_q16: u64,
    next_uf: u64,
    total_packets: u64,
    total_samples: u64,
    total_bytes: u64,
    clamped_packets: u64,
}

impl MicroframeScheduler {
    pub fn new(config: &AudioStreamConfig) -> FeedbackResult<Self> {
        let nom = config.nominal_feedback_q16()?;
        Ok(Self {
            bus_speed: config.bus_speed,
            bytes_per_frame: config.bytes_per_frame(),
            max_packet_bytes: config.max_packet_bytes,
            base_integer_samples: nom.integer_part(),
            active_feedback: nom,
            accumulator_q16: 0,
            next_uf: 0,
            total_packets: 0,
            total_samples: 0,
            total_bytes: 0,
            clamped_packets: 0,
        })
    }
    pub fn active_feedback(&self) -> FeedbackValueQ16_16 {
        self.active_feedback
    }
    pub fn set_active_feedback(&mut self, v: FeedbackValueQ16_16) {
        self.active_feedback = v;
    }
    pub fn next_microframe_index(&self) -> u64 {
        self.next_uf
    }
    pub fn total_packets_scheduled(&self) -> u64 {
        self.total_packets
    }
    pub fn total_samples_scheduled(&self) -> u64 {
        self.total_samples
    }
    pub fn total_bytes_scheduled(&self) -> u64 {
        self.total_bytes
    }
    pub fn clamped_packets_total(&self) -> u64 {
        self.clamped_packets
    }

    pub fn schedule_next_packet(&mut self, mode: FeedbackMode) -> ScheduledPacket {
        let tot = self
            .accumulator_q16
            .saturating_add(u64::from(self.active_feedback.raw()));
        let (mut sc, rem) = ((tot >> 16) as u32, (tot & 0xFFFF) as u32);
        let max_s = if self.bytes_per_frame == 0 {
            0
        } else {
            self.max_packet_bytes / self.bytes_per_frame
        };
        let (clamped, res) = if sc > max_s {
            let ov = sc - max_s;
            sc = max_s;
            self.clamped_packets = self.clamped_packets.saturating_add(1);
            (
                true,
                ((u64::from(ov) << 16).saturating_add(u64::from(rem))).min(u64::from(u32::MAX))
                    as u32,
            )
        } else {
            (false, rem)
        };
        self.accumulator_q16 = u64::from(res);
        let bc = sc.saturating_mul(self.bytes_per_frame);
        let idx = self.next_uf;
        self.next_uf = self.next_uf.saturating_add(1);
        self.total_packets = self.total_packets.saturating_add(1);
        self.total_samples = self.total_samples.saturating_add(u64::from(sc));
        self.total_bytes = self.total_bytes.saturating_add(u64::from(bc));
        ScheduledPacket {
            microframe_index: idx,
            timestamp_ns: idx.saturating_mul(self.bus_speed.nominal_interval_ns()),
            sample_count: sc,
            byte_count: bc,
            sample_delta_from_base: (i64::from(sc) - i64::from(self.base_integer_samples)) as i32,
            residual_q16: res,
            mode,
            clamped_to_max_packet: clamped,
        }
    }

    pub fn schedule_frame_bundle_1ms(&mut self, mode: FeedbackMode) -> Vec<ScheduledPacket> {
        let n = if matches!(self.bus_speed, UsbBusSpeed::FullSpeed) {
            1
        } else {
            8
        };
        (0..n).map(|_| self.schedule_next_packet(mode)).collect()
    }

    pub fn build_schedule_window(
        &mut self,
        count: usize,
        mode: FeedbackMode,
    ) -> FeedbackResult<(Vec<ScheduledPacket>, ScheduleBatchSummary)> {
        if count == 0 {
            return Err(FeedbackError::EmptyScheduleWindow);
        }
        let mut pkts = Vec::with_capacity(count);
        let (mut ts, mut tb, mut mins, mut maxs, mut p1, mut m1, mut cl) =
            (0u64, 0u64, u32::MAX, 0u32, 0usize, 0usize, 0usize);
        for _ in 0..count {
            let p = self.schedule_next_packet(mode);
            ts = ts.saturating_add(u64::from(p.sample_count));
            tb = tb.saturating_add(u64::from(p.byte_count));
            mins = mins.min(p.sample_count);
            maxs = maxs.max(p.sample_count);
            p1 += usize::from(p.sample_delta_from_base > 0);
            m1 += usize::from(p.sample_delta_from_base < 0);
            cl += usize::from(p.clamped_to_max_packet);
            pkts.push(p);
        }
        let n = count as u128;
        let eff =
            ((u128::from(ts) * u128::from(self.bus_speed.frames_per_second()) + n / 2) / n) as u64;
        let fin = pkts.last().map(|p| p.residual_q16).unwrap_or(0);
        Ok((
            pkts,
            ScheduleBatchSummary {
                packet_count: count,
                total_samples: ts,
                total_bytes: tb,
                min_samples_per_packet: mins,
                max_samples_per_packet: maxs,
                nominal_plus_one_count: p1,
                nominal_minus_one_count: m1,
                effective_rate_hz: eff,
                final_residual_q16: fin,
                clamped_packet_count: cl,
            },
        ))
    }

    pub fn reset(&mut self, nom: FeedbackValueQ16_16) {
        self.base_integer_samples = nom.integer_part();
        self.active_feedback = nom;
        self.accumulator_q16 = 0;
        self.next_uf = 0;
        self.total_packets = 0;
        self.total_samples = 0;
        self.total_bytes = 0;
        self.clamped_packets = 0;
    }
}

#[derive(Debug, Clone)]
pub struct ImplicitFeedbackEstimator {
    window_size: usize,
    samples: VecDeque<u32>,
    sum: u64,
    last: Option<FeedbackValueQ16_16>,
    last_uf: Option<u64>,
}

impl ImplicitFeedbackEstimator {
    pub fn new(window_size: usize) -> FeedbackResult<Self> {
        if window_size == 0 || window_size > MAX_IMP_WIN {
            return Err(FeedbackError::InvalidHysteresis(format!(
                "窗口须在 1..={}",
                MAX_IMP_WIN
            )));
        }
        Ok(Self {
            window_size,
            samples: VecDeque::with_capacity(window_size),
            sum: 0,
            last: None,
            last_uf: None,
        })
    }
    pub fn observe_in_packet(&mut self, sc: u32, uf: u64) -> FeedbackResult<FeedbackValueQ16_16> {
        if sc == 0 {
            return Err(FeedbackError::ZeroFeedbackValue);
        }
        if self.samples.len() == self.window_size
            && let Some(o) = self.samples.pop_front()
        {
            self.sum = self.sum.saturating_sub(u64::from(o));
        }
        self.samples.push_back(sc);
        self.sum = self.sum.saturating_add(u64::from(sc));
        let n = self.samples.len() as u128;
        let v = FeedbackValueQ16_16::from_raw(
            u32::try_from((u128::from(self.sum) * u128::from(Q16_ONE) + n / 2) / n)
                .map_err(|_| FeedbackError::ArithmeticOverflow("隐式均值"))?,
        )?;
        self.last = Some(v);
        self.last_uf = Some(uf);
        Ok(v)
    }
    pub fn current_estimate(&self) -> Option<FeedbackValueQ16_16> {
        self.last
    }
    pub fn last_update_microframe(&self) -> Option<u64> {
        self.last_uf
    }
    pub fn sample_count_in_window(&self) -> usize {
        self.samples.len()
    }
    pub fn is_window_full(&self) -> bool {
        self.samples.len() == self.window_size
    }
    pub fn reset(&mut self) {
        self.samples.clear();
        self.sum = 0;
        self.last = None;
        self.last_uf = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwitchReason {
    ExplicitEndpointHealthy,
    ImplicitInStreamHealthy,
    ExplicitTimeoutFallback,
    ExplicitOutOfSpecFallback,
    ImplicitStreamLostFallback,
    BothLostHoldover,
    ManualPreference,
    RecoveredToPreferred,
}

impl SwitchReason {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::ExplicitEndpointHealthy => "显式端点健康",
            Self::ImplicitInStreamHealthy => "隐式流健康",
            Self::ExplicitTimeoutFallback => "显式超时回退",
            Self::ExplicitOutOfSpecFallback => "显式超限回退",
            Self::ImplicitStreamLostFallback => "隐式流中断",
            Self::BothLostHoldover => "双源失效保持",
            Self::ManualPreference => "策略偏好切换",
            Self::RecoveredToPreferred => "主源恢复切回",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchTransition {
    pub microframe_index: u64,
    pub from_mode: FeedbackMode,
    pub to_mode: FeedbackMode,
    pub reason: SwitchReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwitchPolicy {
    pub preferred_mode: FeedbackMode,
    pub explicit_timeout_microframes: u64,
    pub implicit_timeout_microframes: u64,
    pub recover_consecutive_valid: u32,
    pub demote_consecutive_bad: u32,
    pub min_dwell_microframes: u64,
}

impl SwitchPolicy {
    pub fn new(
        pref: FeedbackMode,
        exp_to: u64,
        imp_to: u64,
        rec: u32,
        dem: u32,
        dwell: u64,
    ) -> FeedbackResult<Self> {
        if exp_to == 0 || imp_to == 0 || rec == 0 || dem == 0 {
            return Err(FeedbackError::InvalidHysteresis("阈值须大于0".to_string()));
        }
        Ok(Self {
            preferred_mode: pref,
            explicit_timeout_microframes: exp_to,
            implicit_timeout_microframes: imp_to,
            recover_consecutive_valid: rec,
            demote_consecutive_bad: dem,
            min_dwell_microframes: dwell,
        })
    }
    pub fn standard(preferred_mode: FeedbackMode) -> Self {
        Self {
            preferred_mode,
            explicit_timeout_microframes: 64,
            implicit_timeout_microframes: 64,
            recover_consecutive_valid: 4,
            demote_consecutive_bad: 3,
            min_dwell_microframes: 16,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FeedbackSwitchController {
    policy: SwitchPolicy,
    has_exp: bool,
    has_imp: bool,
    active: FeedbackMode,
    last_sw_uf: u64,
    last_exp_uf: Option<u64>,
    last_imp_uf: Option<u64>,
    exp_ok: u32,
    exp_bad: u32,
    imp_ok: u32,
    imp_bad: u32,
    counters: BTreeMap<FeedbackMode, u64>,
    history: VecDeque<SwitchTransition>,
}

impl FeedbackSwitchController {
    pub fn new(policy: SwitchPolicy, has_exp: bool, has_imp: bool) -> Self {
        let init = Self::resolve(policy.preferred_mode, has_exp, has_imp);
        let mut counters = BTreeMap::new();
        counters.insert(init, 1);
        Self {
            policy,
            has_exp,
            has_imp,
            active: init,
            last_sw_uf: 0,
            last_exp_uf: None,
            last_imp_uf: None,
            exp_ok: 0,
            exp_bad: 0,
            imp_ok: 0,
            imp_bad: 0,
            counters,
            history: VecDeque::with_capacity(MAX_LOG),
        }
    }
    fn resolve(pref: FeedbackMode, exp: bool, imp: bool) -> FeedbackMode {
        match pref {
            FeedbackMode::ExplicitEndpoint if exp => FeedbackMode::ExplicitEndpoint,
            FeedbackMode::ImplicitFeedback if imp => FeedbackMode::ImplicitFeedback,
            _ if exp => FeedbackMode::ExplicitEndpoint,
            _ if imp => FeedbackMode::ImplicitFeedback,
            _ => FeedbackMode::HoldoverFreeRun,
        }
    }
    pub fn active_mode(&self) -> FeedbackMode {
        self.active
    }
    pub fn mode_counters(&self) -> &BTreeMap<FeedbackMode, u64> {
        &self.counters
    }
    pub fn transition_count(&self) -> usize {
        self.history.len()
    }
    fn bump(last: &mut Option<u64>, ok_c: &mut u32, bad_c: &mut u32, uf: u64, ok: bool) {
        if ok {
            *last = Some(uf);
            *ok_c = ok_c.saturating_add(1);
            *bad_c = 0;
        } else {
            *bad_c = bad_c.saturating_add(1);
            *ok_c = 0;
        }
    }
    pub fn record_explicit_result(&mut self, uf: u64, ok: bool) -> Option<SwitchTransition> {
        if !self.has_exp {
            return None;
        }
        Self::bump(
            &mut self.last_exp_uf,
            &mut self.exp_ok,
            &mut self.exp_bad,
            uf,
            ok,
        );
        self.eval(uf, !ok)
    }
    pub fn record_implicit_result(&mut self, uf: u64, ok: bool) -> Option<SwitchTransition> {
        if !self.has_imp {
            return None;
        }
        Self::bump(
            &mut self.last_imp_uf,
            &mut self.imp_ok,
            &mut self.imp_bad,
            uf,
            ok,
        );
        self.eval(uf, false)
    }
    pub fn tick_timeouts(&mut self, uf: u64) -> Option<SwitchTransition> {
        self.eval(uf, false)
    }
    pub fn set_preferred_mode(&mut self, pref: FeedbackMode, uf: u64) -> Option<SwitchTransition> {
        self.policy.preferred_mode = pref;
        let ok = match pref {
            FeedbackMode::ExplicitEndpoint => self.has_exp,
            FeedbackMode::ImplicitFeedback => self.has_imp,
            FeedbackMode::HoldoverFreeRun => true,
        };
        (ok && self.active != pref).then(|| self.apply(uf, pref, SwitchReason::ManualPreference))
    }
    fn stale(has: bool, last: Option<u64>, now: u64, to: u64) -> bool {
        !has || last.map_or(now > to, |p| now.saturating_sub(p) > to)
    }
    fn eval(&mut self, now: u64, exp_trig: bool) -> Option<SwitchTransition> {
        let es = Self::stale(
            self.has_exp,
            self.last_exp_uf,
            now,
            self.policy.explicit_timeout_microframes,
        );
        let is = Self::stale(
            self.has_imp,
            self.last_imp_uf,
            now,
            self.policy.implicit_timeout_microframes,
        );
        let eb = es || self.exp_bad >= self.policy.demote_consecutive_bad;
        let ib = is || self.imp_bad >= self.policy.demote_consecutive_bad;
        let eo = self.has_exp && !es && self.exp_ok >= self.policy.recover_consecutive_valid;
        let io = self.has_imp && !is && self.imp_ok >= self.policy.recover_consecutive_valid;
        let dw = now.saturating_sub(self.last_sw_uf) >= self.policy.min_dwell_microframes;
        match self.active {
            FeedbackMode::ExplicitEndpoint if eb => {
                if self.has_imp && !ib {
                    let r = if exp_trig || self.exp_bad >= self.policy.demote_consecutive_bad {
                        SwitchReason::ExplicitOutOfSpecFallback
                    } else {
                        SwitchReason::ExplicitTimeoutFallback
                    };
                    return Some(self.apply(now, FeedbackMode::ImplicitFeedback, r));
                }
                return Some(self.apply(
                    now,
                    FeedbackMode::HoldoverFreeRun,
                    SwitchReason::BothLostHoldover,
                ));
            }
            FeedbackMode::ImplicitFeedback => {
                if self.policy.preferred_mode == FeedbackMode::ExplicitEndpoint && eo && dw {
                    return Some(self.apply(
                        now,
                        FeedbackMode::ExplicitEndpoint,
                        SwitchReason::RecoveredToPreferred,
                    ));
                }
                if ib {
                    let (t, r) = if self.has_exp && !eb {
                        (
                            FeedbackMode::ExplicitEndpoint,
                            SwitchReason::ImplicitStreamLostFallback,
                        )
                    } else {
                        (
                            FeedbackMode::HoldoverFreeRun,
                            SwitchReason::BothLostHoldover,
                        )
                    };
                    return Some(self.apply(now, t, r));
                }
            }
            FeedbackMode::HoldoverFreeRun => {
                if eo {
                    return Some(self.apply(
                        now,
                        FeedbackMode::ExplicitEndpoint,
                        SwitchReason::ExplicitEndpointHealthy,
                    ));
                }
                if io {
                    return Some(self.apply(
                        now,
                        FeedbackMode::ImplicitFeedback,
                        SwitchReason::ImplicitInStreamHealthy,
                    ));
                }
            }
            _ => {}
        }
        None
    }
    fn apply(&mut self, now: u64, to_mode: FeedbackMode, reason: SwitchReason) -> SwitchTransition {
        let tr = SwitchTransition {
            microframe_index: now,
            from_mode: self.active,
            to_mode,
            reason,
        };
        self.active = to_mode;
        self.last_sw_uf = now;
        let e = self.counters.entry(to_mode).or_insert(0);
        *e = e.saturating_add(1);
        if self.history.len() == MAX_LOG {
            self.history.pop_front();
        }
        self.history.push_back(tr);
        tr
    }
    pub fn reset(&mut self, pref: FeedbackMode) {
        self.policy.preferred_mode = pref;
        self.active = Self::resolve(pref, self.has_exp, self.has_imp);
        self.last_sw_uf = 0;
        self.last_exp_uf = None;
        self.last_imp_uf = None;
        self.exp_ok = 0;
        self.exp_bad = 0;
        self.imp_ok = 0;
        self.imp_bad = 0;
        self.counters.clear();
        self.counters.insert(self.active, 1);
        self.history.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FifoHealthState {
    Healthy,
    LowWarning,
    HighWarning,
    UnderrunRisk,
    OverrunRisk,
    UnderrunOccurred,
    OverrunOccurred,
}

impl FifoHealthState {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::LowWarning => "低水位告警",
            Self::HighWarning => "高水位告警",
            Self::UnderrunRisk => "欠载风险",
            Self::OverrunRisk => "溢出风险",
            Self::UnderrunOccurred => "已欠载",
            Self::OverrunOccurred => "已溢出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopFilterConfig {
    pub capacity_samples: u32,
    pub target_watermark_samples: u32,
    pub low_warning_samples: u32,
    pub high_warning_samples: u32,
    pub underrun_critical_samples: u32,
    pub overrun_critical_samples: u32,
    pub kp_ppm_per_sample: i64,
    pub ki_ppm_per_sample: i64,
    pub integral_limit_ppm: i64,
    pub output_limit_ppm: i64,
    pub ema_alpha_permille: u32,
}

impl LoopFilterConfig {
    pub fn standard_for_rate(rate_hz: u32) -> FeedbackResult<Self> {
        let cap = (rate_hz / 1_000).max(1).saturating_mul(8);
        let c = Self {
            capacity_samples: cap,
            target_watermark_samples: cap / 2,
            low_warning_samples: cap / 4,
            high_warning_samples: (cap * 3) / 4,
            underrun_critical_samples: cap / 8,
            overrun_critical_samples: (cap * 7) / 8,
            kp_ppm_per_sample: 4,
            ki_ppm_per_sample: 1,
            integral_limit_ppm: 250,
            output_limit_ppm: 500,
            ema_alpha_permille: 250,
        };
        c.validate()?;
        Ok(c)
    }
    pub fn validate(&self) -> FeedbackResult<()> {
        let ok = self.capacity_samples >= 16
            && self.underrun_critical_samples < self.low_warning_samples
            && self.low_warning_samples < self.target_watermark_samples
            && self.target_watermark_samples < self.high_warning_samples
            && self.high_warning_samples < self.overrun_critical_samples
            && self.overrun_critical_samples < self.capacity_samples;
        if !ok
            || self.kp_ppm_per_sample < 0
            || self.ki_ppm_per_sample < 0
            || self.integral_limit_ppm <= 0
            || self.output_limit_ppm <= 0
            || self.ema_alpha_permille == 0
            || self.ema_alpha_permille > 1_000
        {
            return Err(FeedbackError::InvalidFifoConfig(
                "容量/阈值/增益参数非法".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopFilterOutput {
    pub current_fill_samples: u32,
    pub fill_ratio_permille: u32,
    pub raw_error_samples: i64,
    pub smoothed_error_samples: i64,
    pub correction_ppm: i64,
    pub adjusted_feedback: FeedbackValueQ16_16,
    pub health_state: FifoHealthState,
    pub estimated_microframes_to_underrun: Option<u64>,
    pub estimated_microframes_to_overrun: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct FifoWatermarkController {
    config: LoopFilterConfig,
    fill: u32,
    integral_ppm: i64,
    err_q8: i64,
    underrun_count: u64,
    overrun_count: u64,
    health: FifoHealthState,
}

impl FifoWatermarkController {
    pub fn new(config: LoopFilterConfig) -> FeedbackResult<Self> {
        config.validate()?;
        Ok(Self {
            fill: config.target_watermark_samples,
            config,
            integral_ppm: 0,
            err_q8: 0,
            underrun_count: 0,
            overrun_count: 0,
            health: FifoHealthState::Healthy,
        })
    }
    pub fn current_fill_samples(&self) -> u32 {
        self.fill
    }
    pub fn underrun_count(&self) -> u64 {
        self.underrun_count
    }
    pub fn overrun_count(&self) -> u64 {
        self.overrun_count
    }
    pub fn last_health_state(&self) -> FifoHealthState {
        self.health
    }
    pub fn integral_ppm(&self) -> i64 {
        self.integral_ppm
    }
    pub fn fill_ratio_permille(&self) -> u32 {
        ((u64::from(self.fill) * 1_000) / u64::from(self.config.capacity_samples.max(1))) as u32
    }

    pub fn step(
        &mut self,
        produced: u32,
        consumed: u32,
        base_fb: FeedbackValueQ16_16,
    ) -> FeedbackResult<LoopFilterOutput> {
        let drift = i64::from(produced) - i64::from(consumed);
        let proj = i64::from(self.fill) + drift;
        let (ur, or) = (proj < 0, proj > i64::from(self.config.capacity_samples));
        if ur {
            self.fill = 0;
            self.underrun_count = self.underrun_count.saturating_add(1);
        } else if or {
            self.fill = self.config.capacity_samples;
            self.overrun_count = self.overrun_count.saturating_add(1);
        } else {
            self.fill = proj as u32;
        }
        let raw_err = i64::from(self.config.target_watermark_samples) - i64::from(self.fill);
        let a = i64::from(self.config.ema_alpha_permille);
        self.err_q8 = (a * raw_err * 256 + (1_000 - a) * self.err_q8) / 1_000;
        let sm = self.err_q8 / 256;
        self.integral_ppm = self
            .integral_ppm
            .saturating_add(sm.saturating_mul(self.config.ki_ppm_per_sample))
            .clamp(
                -self.config.integral_limit_ppm,
                self.config.integral_limit_ppm,
            );
        let corr = sm
            .saturating_mul(self.config.kp_ppm_per_sample)
            .saturating_add(self.integral_ppm)
            .clamp(-self.config.output_limit_ppm, self.config.output_limit_ppm);
        self.health = if ur {
            FifoHealthState::UnderrunOccurred
        } else if or {
            FifoHealthState::OverrunOccurred
        } else if self.fill <= self.config.underrun_critical_samples {
            FifoHealthState::UnderrunRisk
        } else if self.fill >= self.config.overrun_critical_samples {
            FifoHealthState::OverrunRisk
        } else if self.fill <= self.config.low_warning_samples {
            FifoHealthState::LowWarning
        } else if self.fill >= self.config.high_warning_samples {
            FifoHealthState::HighWarning
        } else {
            FifoHealthState::Healthy
        };
        Ok(LoopFilterOutput {
            current_fill_samples: self.fill,
            fill_ratio_permille: self.fill_ratio_permille(),
            raw_error_samples: raw_err,
            smoothed_error_samples: sm,
            correction_ppm: corr,
            adjusted_feedback: base_fb.apply_ppm_offset(corr)?,
            health_state: self.health,
            estimated_microframes_to_underrun: (drift < 0)
                .then(|| u64::from(self.fill) / ((-drift) as u64).max(1)),
            estimated_microframes_to_overrun: (drift > 0).then(|| {
                u64::from(self.config.capacity_samples.saturating_sub(self.fill))
                    / (drift as u64).max(1)
            }),
        })
    }
    pub fn reset(&mut self) {
        self.fill = self.config.target_watermark_samples;
        self.integral_ppm = 0;
        self.err_q8 = 0;
        self.underrun_count = 0;
        self.overrun_count = 0;
        self.health = FifoHealthState::Healthy;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlertKind {
    JitterWarning,
    JitterCritical,
    FeedbackRateSpike,
    FifoUnderrunWarning,
    FifoUnderrunCritical,
    FifoOverrunWarning,
    FifoOverrunCritical,
    PacketSizeOverflow,
    ModeFallbackTriggered,
    ClockHoldoverEntered,
    RecoveryCompleted,
}

impl AlertKind {
    pub fn default_severity(self) -> AlertSeverity {
        match self {
            Self::JitterCritical
            | Self::FifoUnderrunCritical
            | Self::FifoOverrunCritical
            | Self::PacketSizeOverflow
            | Self::ClockHoldoverEntered => AlertSeverity::Critical,
            Self::RecoveryCompleted => AlertSeverity::Info,
            _ => AlertSeverity::Warning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusAlert {
    pub microframe_index: u64,
    pub kind: AlertKind,
    pub severity: AlertSeverity,
    pub detail: String,
    pub observed_value: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JitterStats {
    pub sample_count: usize,
    pub min_delta_ns: i64,
    pub max_delta_ns: i64,
    pub mean_abs_jitter_ns: u64,
    pub rms_jitter_ns: u64,
    pub peak_abs_jitter_ns: u64,
    pub warning_count: u64,
    pub critical_count: u64,
}

#[derive(Debug, Clone)]
pub struct JitterOverloadMonitor {
    nom_ns: u64,
    warn_ns: u64,
    crit_ns: u64,
    cool_uf: u64,
    deltas: VecDeque<i64>,
    last_ts: Option<u64>,
    warns: u64,
    crits: u64,
    last_uf: BTreeMap<AlertKind, u64>,
    severities: BTreeSet<AlertSeverity>,
    alerts: VecDeque<BusAlert>,
}

impl JitterOverloadMonitor {
    pub fn new(
        speed: UsbBusSpeed,
        warn_ns: u64,
        critical_ns: u64,
        cool_uf: u64,
    ) -> FeedbackResult<Self> {
        if warn_ns == 0 || warn_ns >= critical_ns {
            return Err(FeedbackError::InvalidJitterThresholds {
                warn_ns,
                critical_ns,
            });
        }
        Ok(Self {
            nom_ns: speed.nominal_interval_ns(),
            warn_ns,
            crit_ns: critical_ns,
            cool_uf,
            deltas: VecDeque::with_capacity(MAX_ALERTS),
            last_ts: None,
            warns: 0,
            crits: 0,
            last_uf: BTreeMap::new(),
            severities: BTreeSet::new(),
            alerts: VecDeque::with_capacity(MAX_ALERTS),
        })
    }
    pub fn observe_timestamp(&mut self, uf: u64, ts_ns: u64) -> Option<BusAlert> {
        let prev = self.last_ts.replace(ts_ns)?;
        let d = (i128::from(ts_ns) - i128::from(prev) - i128::from(self.nom_ns))
            .clamp(i128::from(i64::MIN / 2), i128::from(i64::MAX / 2)) as i64;
        if self.deltas.len() == MAX_ALERTS {
            self.deltas.pop_front();
        }
        self.deltas.push_back(d);
        let a = d.unsigned_abs();
        if a >= self.crit_ns {
            self.crits = self.crits.saturating_add(1);
            self.emit_alert(
                uf,
                AlertKind::JitterCritical,
                format!("抖动严重：{} ns", d),
                d,
            )
        } else if a >= self.warn_ns {
            self.warns = self.warns.saturating_add(1);
            self.emit_alert(
                uf,
                AlertKind::JitterWarning,
                format!("抖动偏高：{} ns", d),
                d,
            )
        } else {
            None
        }
    }
    pub fn emit_alert(
        &mut self,
        uf: u64,
        kind: AlertKind,
        detail: String,
        observed_value: i64,
    ) -> Option<BusAlert> {
        if self
            .last_uf
            .get(&kind)
            .is_some_and(|l| uf.saturating_sub(*l) < self.cool_uf)
        {
            return None;
        }
        let severity = kind.default_severity();
        self.last_uf.insert(kind, uf);
        self.severities.insert(severity);
        let al = BusAlert {
            microframe_index: uf,
            kind,
            severity,
            detail,
            observed_value,
        };
        if self.alerts.len() == MAX_ALERTS {
            self.alerts.pop_front();
        }
        self.alerts.push_back(al.clone());
        Some(al)
    }
    pub fn clear_active_severities(&mut self) {
        self.severities.clear();
    }
    pub fn active_severities(&self) -> &BTreeSet<AlertSeverity> {
        &self.severities
    }
    pub fn alerts(&self) -> &VecDeque<BusAlert> {
        &self.alerts
    }
    pub fn stats(&self) -> JitterStats {
        if self.deltas.is_empty() {
            return JitterStats {
                sample_count: 0,
                min_delta_ns: 0,
                max_delta_ns: 0,
                mean_abs_jitter_ns: 0,
                rms_jitter_ns: 0,
                peak_abs_jitter_ns: 0,
                warning_count: self.warns,
                critical_count: self.crits,
            };
        }
        let (mut mn, mut mx, mut sa, mut sq, mut pk) = (i64::MAX, i64::MIN, 0u128, 0u128, 0u64);
        for &d in &self.deltas {
            mn = mn.min(d);
            mx = mx.max(d);
            let a = d.unsigned_abs();
            pk = pk.max(a);
            sa = sa.saturating_add(u128::from(a));
            sq = sq.saturating_add(u128::from(a) * u128::from(a));
        }
        let n = self.deltas.len() as u128;
        let (mut x, mut y) = (sq / n, (sq / n + 1) / 2);
        while y < x {
            x = y;
            y = (x + (sq / n) / x) / 2;
        }
        JitterStats {
            sample_count: self.deltas.len(),
            min_delta_ns: mn,
            max_delta_ns: mx,
            mean_abs_jitter_ns: (sa / n) as u64,
            rms_jitter_ns: x as u64,
            peak_abs_jitter_ns: pk,
            warning_count: self.warns,
            critical_count: self.crits,
        }
    }
    pub fn reset(&mut self) {
        self.deltas.clear();
        self.last_ts = None;
        self.warns = 0;
        self.crits = 0;
        self.last_uf.clear();
        self.severities.clear();
        self.alerts.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineTelemetrySnapshot {
    pub stream_id: StreamId,
    pub uac_version: UacVersion,
    pub bus_speed: UsbBusSpeed,
    pub active_mode: FeedbackMode,
    pub nominal_rate_hz: u32,
    pub active_rate_hz: u64,
    pub deviation_ppm: i64,
    pub active_feedback_q16: u32,
    pub fifo_fill_samples: u32,
    pub fifo_fill_permille: u32,
    pub fifo_health: FifoHealthState,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub switch_transition_count: usize,
    pub jitter_rms_ns: u64,
    pub jitter_peak_ns: u64,
    pub total_packets_scheduled: u64,
    pub total_samples_scheduled: u64,
    pub total_bytes_scheduled: u64,
    pub clamped_packets_total: u64,
    pub alert_count: usize,
    pub highest_alert_severity: Option<AlertSeverity>,
}

#[derive(Debug, Clone)]
struct StreamContext {
    config: AudioStreamConfig,
    nom_fb: FeedbackValueQ16_16,
    last_fb: FeedbackValueQ16_16,
    max_step_ppm: i64,
    sched: MicroframeScheduler,
    imp: ImplicitFeedbackEstimator,
    sw: FeedbackSwitchController,
    fifo: FifoWatermarkController,
    jit: JitterOverloadMonitor,
    rej: u64,
    acc: u64,
}

impl StreamContext {
    fn reject(
        &mut self,
        uf: u64,
        q: FeedbackPacketQuality,
        dev: i64,
        step: i64,
        msg: String,
    ) -> FeedbackResult<ParsedFeedbackReport> {
        self.rej = self.rej.saturating_add(1);
        if let Some(tr) = self.sw.record_explicit_result(uf, false) {
            self.tr_alert(tr);
        }
        let _ = self.jit.emit_alert(
            uf,
            AlertKind::FeedbackRateSpike,
            msg,
            if step != 0 { step } else { dev },
        );
        Ok(ParsedFeedbackReport {
            value: self.last_fb,
            quality: q,
            deviation_ppm: dev,
            step_delta_ppm: step,
            estimated_rate_hz: self.last_fb.to_sample_rate_hz(self.config.bus_speed)?,
        })
    }
    fn tr_alert(&mut self, tr: SwitchTransition) {
        let kind = match tr.to_mode {
            FeedbackMode::HoldoverFreeRun => AlertKind::ClockHoldoverEntered,
            _ if matches!(
                tr.reason,
                SwitchReason::RecoveredToPreferred
                    | SwitchReason::ExplicitEndpointHealthy
                    | SwitchReason::ImplicitInStreamHealthy
            ) =>
            {
                AlertKind::RecoveryCompleted
            }
            _ => AlertKind::ModeFallbackTriggered,
        };
        let _ = self.jit.emit_alert(
            tr.microframe_index,
            kind,
            format!(
                "{}->{}：{}",
                tr.from_mode.display_name(),
                tr.to_mode.display_name(),
                tr.reason.display_name()
            ),
            0,
        );
    }
}

#[derive(Debug, Clone, Default)]
pub struct UsbIsochronousFeedbackEngine {
    streams: BTreeMap<StreamId, StreamContext>,
    active_id: Option<StreamId>,
}

impl UsbIsochronousFeedbackEngine {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn stream_count(&self) -> usize {
        self.streams.len()
    }
    pub fn active_stream_id(&self) -> Option<StreamId> {
        self.active_id
    }
    pub fn list_stream_ids(&self) -> Vec<StreamId> {
        self.streams.keys().copied().collect()
    }
    fn get(&self, id: StreamId) -> FeedbackResult<&StreamContext> {
        self.streams
            .get(&id)
            .ok_or(FeedbackError::StreamNotFound(id.get()))
    }
    fn get_mut(&mut self, id: StreamId) -> FeedbackResult<&mut StreamContext> {
        self.streams
            .get_mut(&id)
            .ok_or(FeedbackError::StreamNotFound(id.get()))
    }

    pub fn register_stream(
        &mut self,
        config: AudioStreamConfig,
        loop_cfg: LoopFilterConfig,
        policy: SwitchPolicy,
        imp_win: usize,
        max_step_ppm: i64,
        warn_ns: u64,
        crit_ns: u64,
    ) -> FeedbackResult<()> {
        config.validate()?;
        if max_step_ppm <= 0 {
            return Err(FeedbackError::InvalidFifoConfig(
                "阶跃频偏须大于0".to_string(),
            ));
        }
        if self.streams.contains_key(&config.stream_id) {
            return Err(FeedbackError::DuplicateStreamId(config.stream_id.get()));
        }
        let (nom, id) = (config.nominal_feedback_q16()?, config.stream_id);
        let ctx = StreamContext {
            sched: MicroframeScheduler::new(&config)?,
            imp: ImplicitFeedbackEstimator::new(imp_win)?,
            sw: FeedbackSwitchController::new(
                policy,
                config.explicit_feedback_endpoint.is_some(),
                config.implicit_feedback_endpoint.is_some(),
            ),
            fifo: FifoWatermarkController::new(loop_cfg)?,
            jit: JitterOverloadMonitor::new(config.bus_speed, warn_ns, crit_ns, 8)?,
            config,
            nom_fb: nom,
            last_fb: nom,
            max_step_ppm,
            rej: 0,
            acc: 0,
        };
        self.streams.insert(id, ctx);
        if self.active_id.is_none() {
            self.active_id = Some(id);
        }
        Ok(())
    }
    pub fn unregister_stream(&mut self, id: StreamId) -> FeedbackResult<()> {
        if self.streams.remove(&id).is_none() {
            return Err(FeedbackError::StreamNotFound(id.get()));
        }
        if self.active_id == Some(id) {
            self.active_id = self.streams.keys().next().copied();
        }
        Ok(())
    }
    pub fn select_active_stream(&mut self, id: StreamId) -> FeedbackResult<()> {
        let _ = self.get(id)?;
        self.active_id = Some(id);
        Ok(())
    }
    pub fn process_explicit_feedback_bytes(
        &mut self,
        id: StreamId,
        bytes: &[u8],
        uf: u64,
    ) -> FeedbackResult<ParsedFeedbackReport> {
        let c = self.get_mut(id)?;
        let parsed = if matches!(c.config.bus_speed, UsbBusSpeed::FullSpeed) {
            FeedbackValueQ16_16::from_le_bytes_fs_q10_14(bytes)
        } else {
            FeedbackValueQ16_16::from_le_bytes_uac23(bytes)
        };
        let val = match parsed {
            Ok(v) => v,
            Err(e) => {
                return c.reject(
                    uf,
                    FeedbackPacketQuality::BusErrorCorrupted,
                    c.last_fb.deviation_ppm(c.nom_fb),
                    0,
                    e.to_string(),
                );
            }
        };
        let dev = match val.validate_against_nominal(c.nom_fb, c.config.max_deviation_ppm) {
            Ok(d) => d,
            Err(_) => {
                let d = val.deviation_ppm(c.nom_fb);
                return c.reject(
                    uf,
                    FeedbackPacketQuality::OutOfSpecRejected,
                    d,
                    0,
                    format!("频偏 {} ppm", d),
                );
            }
        };
        let step = val.deviation_ppm(c.last_fb);
        if step.abs() > c.max_step_ppm {
            return c.reject(
                uf,
                FeedbackPacketQuality::StepJumpRejected,
                dev,
                step,
                format!("阶跃 {} ppm", step),
            );
        }
        c.last_fb = val;
        c.acc = c.acc.saturating_add(1);
        if let Some(tr) = c.sw.record_explicit_result(uf, true) {
            c.tr_alert(tr);
        }
        if c.sw.active_mode() == FeedbackMode::ExplicitEndpoint {
            c.sched.set_active_feedback(val);
        }
        let quality = if dev.abs() <= 50 {
            FeedbackPacketQuality::Nominal
        } else {
            FeedbackPacketQuality::SlightDrift
        };
        Ok(ParsedFeedbackReport {
            value: val,
            quality,
            deviation_ppm: dev,
            step_delta_ppm: step,
            estimated_rate_hz: val.to_sample_rate_hz(c.config.bus_speed)?,
        })
    }
    pub fn process_implicit_in_packet(
        &mut self,
        id: StreamId,
        sc: u32,
        uf: u64,
    ) -> FeedbackResult<ParsedFeedbackReport> {
        let c = self.get_mut(id)?;
        let Ok(est) = c.imp.observe_in_packet(sc, uf) else {
            if let Some(tr) = c.sw.record_implicit_result(uf, false) {
                c.tr_alert(tr);
            }
            return Ok(ParsedFeedbackReport {
                value: c.last_fb,
                quality: FeedbackPacketQuality::BusErrorCorrupted,
                deviation_ppm: c.last_fb.deviation_ppm(c.nom_fb),
                step_delta_ppm: 0,
                estimated_rate_hz: c.last_fb.to_sample_rate_hz(c.config.bus_speed)?,
            });
        };
        let (dev, ok) = (
            est.deviation_ppm(c.nom_fb),
            est.validate_against_nominal(c.nom_fb, c.config.max_deviation_ppm)
                .is_ok(),
        );
        if let Some(tr) = c.sw.record_implicit_result(uf, ok) {
            c.tr_alert(tr);
        }
        let quality = if ok {
            if c.sw.active_mode() == FeedbackMode::ImplicitFeedback {
                c.last_fb = est;
                c.sched.set_active_feedback(est);
            }
            if dev.abs() <= 50 {
                FeedbackPacketQuality::Nominal
            } else {
                FeedbackPacketQuality::SlightDrift
            }
        } else {
            FeedbackPacketQuality::OutOfSpecRejected
        };
        Ok(ParsedFeedbackReport {
            value: est,
            quality,
            deviation_ppm: dev,
            step_delta_ppm: 0,
            estimated_rate_hz: est.to_sample_rate_hz(c.config.bus_speed)?,
        })
    }
    pub fn tick_microframe(
        &mut self,
        id: StreamId,
        ts_ns: u64,
        produced: u32,
        consumed: u32,
    ) -> FeedbackResult<(ScheduledPacket, LoopFilterOutput)> {
        let c = self.get_mut(id)?;
        let uf = c.sched.next_microframe_index();
        let _ = c.jit.observe_timestamp(uf, ts_ns);
        if let Some(tr) = c.sw.tick_timeouts(uf) {
            c.tr_alert(tr);
        }
        let mode = c.sw.active_mode();
        let base = match mode {
            FeedbackMode::ExplicitEndpoint => c.last_fb,
            FeedbackMode::ImplicitFeedback => c.imp.current_estimate().unwrap_or(c.nom_fb),
            FeedbackMode::HoldoverFreeRun => c.nom_fb,
        };
        let out = c.fifo.step(produced, consumed, base)?;
        let kind = match out.health_state {
            FifoHealthState::UnderrunOccurred => Some(AlertKind::FifoUnderrunCritical),
            FifoHealthState::UnderrunRisk | FifoHealthState::LowWarning => {
                Some(AlertKind::FifoUnderrunWarning)
            }
            FifoHealthState::OverrunOccurred => Some(AlertKind::FifoOverrunCritical),
            FifoHealthState::OverrunRisk | FifoHealthState::HighWarning => {
                Some(AlertKind::FifoOverrunWarning)
            }
            FifoHealthState::Healthy => None,
        };
        if let Some(k) = kind {
            let _ = c.jit.emit_alert(
                uf,
                k,
                format!("FIFO {}", out.current_fill_samples),
                i64::from(out.current_fill_samples),
            );
        }
        c.sched.set_active_feedback(out.adjusted_feedback);
        let pkt = c.sched.schedule_next_packet(mode);
        if pkt.clamped_to_max_packet {
            let _ = c.jit.emit_alert(
                pkt.microframe_index,
                AlertKind::PacketSizeOverflow,
                format!("钳位 {}", c.config.max_packet_bytes),
                i64::from(pkt.byte_count),
            );
        }
        Ok((pkt, out))
    }
    pub fn build_schedule_window(
        &mut self,
        id: StreamId,
        count: usize,
    ) -> FeedbackResult<(Vec<ScheduledPacket>, ScheduleBatchSummary)> {
        let c = self.get_mut(id)?;
        let m = c.sw.active_mode();
        c.sched.build_schedule_window(count, m)
    }
    pub fn snapshot_telemetry(&self, id: StreamId) -> FeedbackResult<EngineTelemetrySnapshot> {
        let c = self.get(id)?;
        let (fb, j) = (c.sched.active_feedback(), c.jit.stats());
        Ok(EngineTelemetrySnapshot {
            stream_id: c.config.stream_id,
            uac_version: c.config.uac_version,
            bus_speed: c.config.bus_speed,
            active_mode: c.sw.active_mode(),
            nominal_rate_hz: c.config.nominal_sample_rate_hz,
            active_rate_hz: fb.to_sample_rate_hz(c.config.bus_speed)?,
            deviation_ppm: fb.deviation_ppm(c.nom_fb),
            active_feedback_q16: fb.raw(),
            fifo_fill_samples: c.fifo.current_fill_samples(),
            fifo_fill_permille: c.fifo.fill_ratio_permille(),
            fifo_health: c.fifo.last_health_state(),
            underrun_count: c.fifo.underrun_count(),
            overrun_count: c.fifo.overrun_count(),
            switch_transition_count: c.sw.transition_count(),
            jitter_rms_ns: j.rms_jitter_ns,
            jitter_peak_ns: j.peak_abs_jitter_ns,
            total_packets_scheduled: c.sched.total_packets_scheduled(),
            total_samples_scheduled: c.sched.total_samples_scheduled(),
            total_bytes_scheduled: c.sched.total_bytes_scheduled(),
            clamped_packets_total: c.sched.clamped_packets_total(),
            alert_count: c.jit.alerts().len(),
            highest_alert_severity: c.jit.active_severities().iter().next_back().copied(),
        })
    }
    pub fn accepted_feedback_count(&self, id: StreamId) -> FeedbackResult<u64> {
        Ok(self.get(id)?.acc)
    }
    pub fn rejected_feedback_count(&self, id: StreamId) -> FeedbackResult<u64> {
        Ok(self.get(id)?.rej)
    }
    pub fn set_preferred_mode(
        &mut self,
        id: StreamId,
        pref: FeedbackMode,
        uf: u64,
    ) -> FeedbackResult<Option<SwitchTransition>> {
        let c = self.get_mut(id)?;
        let tr = c.sw.set_preferred_mode(pref, uf);
        if let Some(t) = tr {
            c.tr_alert(t);
        }
        Ok(tr)
    }
    pub fn reset_stream(&mut self, id: StreamId) -> FeedbackResult<()> {
        let c = self.get_mut(id)?;
        c.last_fb = c.nom_fb;
        c.sched.reset(c.nom_fb);
        c.imp.reset();
        c.sw.reset(c.config.preferred_mode);
        c.fifo.reset();
        c.jit.reset();
        c.rej = 0;
        c.acc = 0;
        Ok(())
    }
    pub fn export_diagnostic_lines(&self, id: StreamId) -> FeedbackResult<Vec<String>> {
        let s = self.snapshot_telemetry(id)?;
        Ok(vec![
            format!("流标识: {}", s.stream_id.get()),
            format!(
                "协议/速率: {} / {}",
                s.uac_version.display_name(),
                s.bus_speed.display_name()
            ),
            format!("反馈模式: {}", s.active_mode.display_name()),
            format!(
                "采样率: {}/{} Hz ({} ppm)",
                s.nominal_rate_hz, s.active_rate_hz, s.deviation_ppm
            ),
            format!(
                "FIFO: {} 帧 ({}‰) {}",
                s.fifo_fill_samples,
                s.fifo_fill_permille,
                s.fifo_health.display_name()
            ),
            format!("欠载/溢出: {}/{}", s.underrun_count, s.overrun_count),
            format!("抖动 RMS/峰值: {}/{} ns", s.jitter_rms_ns, s.jitter_peak_ns),
            format!(
                "调度: {}包/{}帧/{}B 钳位{}",
                s.total_packets_scheduled,
                s.total_samples_scheduled,
                s.total_bytes_scheduled,
                s.clamped_packets_total
            ),
            format!(
                "切换: {} 告警: {}",
                s.switch_transition_count, s.alert_count
            ),
        ])
    }
}

#[cfg(test)]
mod tests;
