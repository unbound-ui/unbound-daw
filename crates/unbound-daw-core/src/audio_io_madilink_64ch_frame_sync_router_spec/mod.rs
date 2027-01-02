use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MADI_CHANNELS: u8 = 64;
const LEGACY_MADI_CHANNELS: u8 = 56;
const MADI_LINE_RATE_MBPS: f64 = 125.0;
const MADI_PAYLOAD_RATE_MBPS: f64 = 100.0;
const MAX_CHANNEL_DELAY_SAMPLES: u32 = 4096;
const MIN_GAIN_DB_TENTHS: i16 = -600;
const MAX_GAIN_DB_TENTHS: i16 = 120;
const PCM24_MIN: i32 = -8_388_608;
const PCM24_MAX: i32 = 8_388_607;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_SWITCHOVER_HISTORY: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MadiRouterError {
    InvalidSampleRate(u32),
    InvalidChannelIndex {
        channel: u8,
        max_channels: u8,
    },
    InvalidChannelRange {
        start: u8,
        end: u8,
        max_channels: u8,
    },
    ChannelCapacityExceeded {
        requested: u8,
        max_channels: u8,
    },
    InvalidGainDbTenths {
        gain_db_tenths: i16,
        min_db_tenths: i16,
        max_db_tenths: i16,
    },
    InvalidOpticalPowerDbm(String),
    InvalidDelaySamples {
        delay: u32,
        max_delay: u32,
    },
    InvalidClockTolerancePpm(String),
    InvalidBitErrorRate(String),
    InvalidFrameSyncThreshold(u32),
    InvalidSkewLimitSamples(u32),
    SameFiberEndpoints(String),
    BothFibersUnavailable(String),
    RouteNotFound(u8),
    MatrixGroupNotFound(String),
    MatrixGroupAlreadyExists(String),
    SalvoNotFound(String),
    ManualLockoutActive(String),
    SwitchoverCooldownActive {
        remaining_ms: u64,
    },
    InvalidTimestamp {
        current_ms: u64,
        previous_ms: u64,
    },
    SnapshotIntegrityMismatch {
        recorded: u64,
        actual: u64,
    },
    EmptyIdentifier(String),
    IncompatibleFrameFormat(String),
}

impl MadiRouterError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate(rate) => {
                format!(
                    "不支持的 MADI 采样率：{rate} Hz，仅支持 44100/48000/88200/96000/176400/192000 Hz"
                )
            }
            Self::InvalidChannelIndex {
                channel,
                max_channels,
            } => {
                format!("MADI 通道编号越界：{channel}，有效范围为 1..={max_channels}")
            }
            Self::InvalidChannelRange {
                start,
                end,
                max_channels,
            } => {
                format!("MADI 通道区间无效：{start}..={end}，有效上限为 {max_channels}")
            }
            Self::ChannelCapacityExceeded {
                requested,
                max_channels,
            } => {
                format!("请求路由通道数 {requested} 超出当前帧格式容量上限 {max_channels}")
            }
            Self::InvalidGainDbTenths {
                gain_db_tenths,
                min_db_tenths,
                max_db_tenths,
            } => {
                format!(
                    "通道增益值 {gain_db_tenths}（0.1 dB）越界，允许范围 {min_db_tenths}..={max_db_tenths}"
                )
            }
            Self::InvalidOpticalPowerDbm(detail) => {
                format!("光功率遥测数值无效：{detail}")
            }
            Self::InvalidDelaySamples { delay, max_delay } => {
                format!("通道延时补偿 {delay} 采样点超出上限 {max_delay}")
            }
            Self::InvalidClockTolerancePpm(detail) => {
                format!("时钟频偏容差参数无效：{detail}")
            }
            Self::InvalidBitErrorRate(detail) => {
                format!("误码率阈值参数无效：{detail}")
            }
            Self::InvalidFrameSyncThreshold(value) => {
                format!("帧同步锁定或失锁阈值必须大于 0，当前值为 {value}")
            }
            Self::InvalidSkewLimitSamples(value) => {
                format!(
                    "双光纤对齐偏斜上限无效：{value}，允许范围为 1..={MAX_CHANNEL_DELAY_SAMPLES}"
                )
            }
            Self::SameFiberEndpoints(id) => {
                format!("主备光纤链路标识不能相同：{id}")
            }
            Self::BothFibersUnavailable(pair_id) => {
                format!("冗余光纤对 {pair_id} 的主备链路均不可用，无法执行无缝倒换")
            }
            Self::RouteNotFound(dst) => {
                format!("目标通道 {dst} 当前未配置路由")
            }
            Self::MatrixGroupNotFound(id) => {
                format!("未找到指定的通道编组：{id}")
            }
            Self::MatrixGroupAlreadyExists(id) => {
                format!("通道编组已存在：{id}")
            }
            Self::SalvoNotFound(name) => {
                format!("未找到指定的路由快照预设：{name}")
            }
            Self::ManualLockoutActive(pair_id) => {
                format!("冗余光纤对 {pair_id} 已启用人工锁定，禁止自动或外部倒换")
            }
            Self::SwitchoverCooldownActive { remaining_ms } => {
                format!("冗余倒换处于防抖冷却期，剩余 {remaining_ms} 毫秒")
            }
            Self::InvalidTimestamp {
                current_ms,
                previous_ms,
            } => {
                format!("遥测时间戳倒退：当前 {current_ms} 毫秒早于上次 {previous_ms} 毫秒")
            }
            Self::SnapshotIntegrityMismatch { recorded, actual } => {
                format!("路由快照校验和不匹配：期望 0x{recorded:016x}，实际 0x{actual:016x}")
            }
            Self::EmptyIdentifier(field) => {
                format!("标识符字段不能为空：{field}")
            }
            Self::IncompatibleFrameFormat(detail) => {
                format!("MADI 帧格式与采样率组合不兼容：{detail}")
            }
        }
    }
}

impl fmt::Display for MadiRouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for MadiRouterError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiSampleRate {
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
}

impl MadiSampleRate {
    pub fn from_hz(hz: u32) -> Result<Self, MadiRouterError> {
        match hz {
            44_100 => Ok(Self::Rate44100),
            48_000 => Ok(Self::Rate48000),
            88_200 => Ok(Self::Rate88200),
            96_000 => Ok(Self::Rate96000),
            176_400 => Ok(Self::Rate176400),
            192_000 => Ok(Self::Rate192000),
            other => Err(MadiRouterError::InvalidSampleRate(other)),
        }
    }

    pub fn hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate88200 => 88_200,
            Self::Rate96000 => 96_000,
            Self::Rate176400 => 176_400,
            Self::Rate192000 => 192_000,
        }
    }

    pub fn speed_factor(self) -> u8 {
        match self {
            Self::Rate44100 | Self::Rate48000 => 1,
            Self::Rate88200 | Self::Rate96000 => 2,
            Self::Rate176400 | Self::Rate192000 => 4,
        }
    }

    pub fn frame_period_ns(self) -> f64 {
        1_000_000_000.0 / f64::from(self.hz())
    }

    pub fn is_smux(self) -> bool {
        self.speed_factor() > 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiChannelFormat {
    Legacy56Ch,
    Extended64Ch,
}

impl MadiChannelFormat {
    pub fn base_channels(self) -> u8 {
        match self {
            Self::Legacy56Ch => LEGACY_MADI_CHANNELS,
            Self::Extended64Ch => MAX_MADI_CHANNELS,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Legacy56Ch => "AES10 56 通道标准模式",
            Self::Extended64Ch => "AES10 64 通道扩展模式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameMode {
    Frame48kLegacySmux,
    Frame96kNative,
}

impl MadiFrameMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Frame48kLegacySmux => "48k 传统帧（S/MUX 复用）",
            Self::Frame96kNative => "96k 原生高速帧",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiPhysicalLayer {
    OpticalMultiModeSc,
    OpticalSingleModeSc,
    CoaxialBnc75Ohm,
    SfpLcDuplex,
}

impl MadiPhysicalLayer {
    pub fn max_reach_meters(self) -> u32 {
        match self {
            Self::OpticalMultiModeSc => 2_000,
            Self::OpticalSingleModeSc => 10_000,
            Self::CoaxialBnc75Ohm => 100,
            Self::SfpLcDuplex => 10_000,
        }
    }

    pub fn nominal_rx_min_dbm(self) -> f64 {
        match self {
            Self::OpticalMultiModeSc => -30.0,
            Self::OpticalSingleModeSc => -28.0,
            Self::CoaxialBnc75Ohm => -20.0,
            Self::SfpLcDuplex => -26.0,
        }
    }

    pub fn nominal_rx_max_dbm(self) -> f64 {
        match self {
            Self::OpticalMultiModeSc => -12.0,
            Self::OpticalSingleModeSc => -3.0,
            Self::CoaxialBnc75Ohm => 0.0,
            Self::SfpLcDuplex => -3.0,
        }
    }

    pub fn warning_rx_dbm(self) -> f64 {
        match self {
            Self::OpticalMultiModeSc => -25.0,
            Self::OpticalSingleModeSc => -23.0,
            Self::CoaxialBnc75Ohm => -16.0,
            Self::SfpLcDuplex => -21.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OpticalMultiModeSc => "多模光纤 SC 双工（1300nm）",
            Self::OpticalSingleModeSc => "单模光纤 SC 双工（1310nm）",
            Self::CoaxialBnc75Ohm => "75 欧姆同轴 BNC",
            Self::SfpLcDuplex => "SFP 光模块 LC 双工",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadiFrameSpec {
    pub sample_rate: MadiSampleRate,
    pub channel_format: MadiChannelFormat,
    pub frame_mode: MadiFrameMode,
}

impl MadiFrameSpec {
    pub fn new(
        sample_rate: MadiSampleRate,
        channel_format: MadiChannelFormat,
        frame_mode: MadiFrameMode,
    ) -> Result<Self, MadiRouterError> {
        if frame_mode == MadiFrameMode::Frame96kNative && sample_rate.speed_factor() == 1 {
            return Err(MadiRouterError::IncompatibleFrameFormat(
                "单倍采样率（44.1/48 kHz）不能启用 96k 原生高速帧".to_string(),
            ));
        }
        Ok(Self {
            sample_rate,
            channel_format,
            frame_mode,
        })
    }

    pub fn standard_64ch_48k() -> Self {
        Self {
            sample_rate: MadiSampleRate::Rate48000,
            channel_format: MadiChannelFormat::Extended64Ch,
            frame_mode: MadiFrameMode::Frame48kLegacySmux,
        }
    }

    pub fn effective_channels(self) -> u8 {
        self.channel_format.base_channels() / self.sample_rate.speed_factor()
    }

    pub fn subframes_per_frame(self) -> u8 {
        match self.frame_mode {
            MadiFrameMode::Frame48kLegacySmux => self.channel_format.base_channels(),
            MadiFrameMode::Frame96kNative => self.effective_channels(),
        }
    }

    pub fn line_rate_mbps(self) -> f64 {
        let _ = self;
        MADI_LINE_RATE_MBPS
    }

    pub fn payload_rate_mbps(self) -> f64 {
        let _ = self;
        MADI_PAYLOAD_RATE_MBPS
    }

    pub fn active_bit_rate_mbps(self) -> f64 {
        let bits_per_frame = f64::from(self.effective_channels()) * 32.0;
        (bits_per_frame * f64::from(self.sample_rate.hz())) / 1_000_000.0
    }

    pub fn bit_budget_utilization_pct(self) -> f64 {
        (self.active_bit_rate_mbps() / self.payload_rate_mbps()) * 100.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadiSubframeWord {
    pub channel_index: u8,
    pub pcm24: i32,
    pub validity: bool,
    pub user_bit: bool,
    pub channel_status: bool,
    pub is_channel_zero: bool,
    pub is_active: bool,
    pub is_block_start: bool,
    pub parity: bool,
}

impl MadiSubframeWord {
    pub fn new(
        channel_index: u8,
        pcm24: i32,
        validity: bool,
        user_bit: bool,
        channel_status: bool,
        is_active: bool,
        is_block_start: bool,
    ) -> Result<Self, MadiRouterError> {
        if channel_index >= MAX_MADI_CHANNELS {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: channel_index.saturating_add(1),
                max_channels: MAX_MADI_CHANNELS,
            });
        }
        let clamped_pcm = pcm24.clamp(PCM24_MIN, PCM24_MAX);
        let mut word = Self {
            channel_index,
            pcm24: clamped_pcm,
            validity,
            user_bit,
            channel_status,
            is_channel_zero: channel_index == 0,
            is_active,
            is_block_start,
            parity: false,
        };
        let raw_without_parity = word.encode_without_parity();
        word.parity = compute_even_parity(raw_without_parity);
        Ok(word)
    }

    fn encode_without_parity(&self) -> u32 {
        let mut raw: u32 = 0;
        if self.is_channel_zero {
            raw |= 1 << 0;
        }
        if self.is_active {
            raw |= 1 << 1;
        }
        if self.is_block_start {
            raw |= 1 << 2;
        }
        let pcm_bits = (self.pcm24 as u32) & 0x00ff_ffff;
        raw |= pcm_bits << 4;
        if self.validity {
            raw |= 1 << 28;
        }
        if self.user_bit {
            raw |= 1 << 29;
        }
        if self.channel_status {
            raw |= 1 << 30;
        }
        raw
    }

    pub fn encode_32bit(&self) -> u32 {
        let mut raw = self.encode_without_parity();
        if self.parity {
            raw |= 1 << 31;
        }
        raw
    }

    pub fn decode_32bit(raw: u32, channel_index: u8) -> Result<Self, MadiRouterError> {
        if channel_index >= MAX_MADI_CHANNELS {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: channel_index.saturating_add(1),
                max_channels: MAX_MADI_CHANNELS,
            });
        }
        let is_channel_zero = (raw & (1 << 0)) != 0;
        let is_active = (raw & (1 << 1)) != 0;
        let is_block_start = (raw & (1 << 2)) != 0;
        let unsigned_pcm = (raw >> 4) & 0x00ff_ffff;
        let pcm24 = if (unsigned_pcm & 0x0080_0000) != 0 {
            (unsigned_pcm | 0xff00_0000) as i32
        } else {
            unsigned_pcm as i32
        };
        let validity = (raw & (1 << 28)) != 0;
        let user_bit = (raw & (1 << 29)) != 0;
        let channel_status = (raw & (1 << 30)) != 0;
        let parity = (raw & (1 << 31)) != 0;
        Ok(Self {
            channel_index,
            pcm24,
            validity,
            user_bit,
            channel_status,
            is_channel_zero,
            is_active,
            is_block_start,
            parity,
        })
    }

    pub fn verify_parity(&self) -> bool {
        let raw = self.encode_32bit();
        raw.count_ones().is_multiple_of(2)
    }
}

pub fn compute_even_parity(raw_without_msb: u32) -> bool {
    let masked = raw_without_msb & 0x7fff_ffff;
    !masked.count_ones().is_multiple_of(2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSyncSource {
    InternalMaster,
    ExternalWordClockBnc,
    MadiPrimaryRx,
    MadiSecondaryRx,
    Ptpv2Grandmaster,
}

impl ClockSyncSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InternalMaster => "内部主晶振时钟",
            Self::ExternalWordClockBnc => "外部 BNC 字时钟",
            Self::MadiPrimaryRx => "主光纤 MADI 接收恢复时钟",
            Self::MadiSecondaryRx => "备光纤 MADI 接收恢复时钟",
            Self::Ptpv2Grandmaster => "PTPv2 精准时间主时钟",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameSyncState {
    Unlocked,
    HuntingSyncSymbol,
    ConfirmingLock,
    Locked,
    Holdover,
    SlipFault,
}

impl FrameSyncState {
    pub fn is_usable_for_audio(self) -> bool {
        matches!(self, Self::Locked | Self::Holdover)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::HuntingSyncSymbol => "正在搜索同步符号",
            Self::ConfirmingLock => "正在确认帧锁定",
            Self::Locked => "已稳定锁定",
            Self::Holdover => "保持模式",
            Self::SlipFault => "帧滑步故障",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiberRole {
    Primary,
    Secondary,
}

impl FiberRole {
    pub fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主光纤",
            Self::Secondary => "备光纤",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiberLinkHealth {
    Optimal,
    DegradedOptical,
    DegradedClock,
    LossOfSync,
    LossOfSignal,
}

impl FiberLinkHealth {
    pub fn is_healthy(self) -> bool {
        self == Self::Optimal
    }

    pub fn is_degraded(self) -> bool {
        matches!(self, Self::DegradedOptical | Self::DegradedClock)
    }

    pub fn is_failed(self) -> bool {
        matches!(self, Self::LossOfSync | Self::LossOfSignal)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optimal => "优良",
            Self::DegradedOptical => "光功率劣化",
            Self::DegradedClock => "时钟频偏劣化",
            Self::LossOfSync => "帧同步丢失",
            Self::LossOfSignal => "光信号丢失",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameSyncPolicy {
    pub lock_confirm_frames: u32,
    pub unlock_loss_frames: u32,
    pub max_ppm_deviation: f64,
    pub max_ber_threshold: f64,
    pub holdover_max_ms: u64,
    pub auto_slip_recovery: bool,
}

impl FrameSyncPolicy {
    pub fn broadcast_default() -> Self {
        Self {
            lock_confirm_frames: 8,
            unlock_loss_frames: 3,
            max_ppm_deviation: 50.0,
            max_ber_threshold: 1.0e-9,
            holdover_max_ms: 500,
            auto_slip_recovery: true,
        }
    }

    pub fn validate(&self) -> Result<(), MadiRouterError> {
        if self.lock_confirm_frames == 0 {
            return Err(MadiRouterError::InvalidFrameSyncThreshold(
                self.lock_confirm_frames,
            ));
        }
        if self.unlock_loss_frames == 0 {
            return Err(MadiRouterError::InvalidFrameSyncThreshold(
                self.unlock_loss_frames,
            ));
        }
        if !self.max_ppm_deviation.is_finite()
            || self.max_ppm_deviation <= 0.0
            || self.max_ppm_deviation > 1000.0
        {
            return Err(MadiRouterError::InvalidClockTolerancePpm(format!(
                "最大时钟频偏须在 (0, 1000] ppm 范围内，当前为 {}",
                self.max_ppm_deviation
            )));
        }
        if !self.max_ber_threshold.is_finite()
            || self.max_ber_threshold <= 0.0
            || self.max_ber_threshold >= 1.0
        {
            return Err(MadiRouterError::InvalidBitErrorRate(format!(
                "最大误码率阈值须在 (0, 1) 范围内，当前为 {}",
                self.max_ber_threshold
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FiberLinkTelemetry {
    pub timestamp_ms: u64,
    pub sync_symbol_detected: bool,
    pub optical_rx_dbm: f64,
    pub optical_tx_dbm: f64,
    pub clock_offset_ppm: f64,
    pub bit_error_rate: f64,
    pub parity_errors: u32,
    pub code_violations_4b5b: u32,
    pub frame_counter: u64,
}

impl FiberLinkTelemetry {
    pub fn validate(&self) -> Result<(), MadiRouterError> {
        if !self.optical_rx_dbm.is_finite()
            || self.optical_rx_dbm < -60.0
            || self.optical_rx_dbm > 10.0
        {
            return Err(MadiRouterError::InvalidOpticalPowerDbm(format!(
                "接收光功率 {} dBm 超出 [-60.0, 10.0] 合理范围",
                self.optical_rx_dbm
            )));
        }
        if !self.optical_tx_dbm.is_finite()
            || self.optical_tx_dbm < -40.0
            || self.optical_tx_dbm > 15.0
        {
            return Err(MadiRouterError::InvalidOpticalPowerDbm(format!(
                "发射光功率 {} dBm 超出 [-40.0, 15.0] 合理范围",
                self.optical_tx_dbm
            )));
        }
        if !self.clock_offset_ppm.is_finite() || self.clock_offset_ppm.abs() > 100_000.0 {
            return Err(MadiRouterError::InvalidClockTolerancePpm(format!(
                "实测时钟频偏 {} ppm 非法",
                self.clock_offset_ppm
            )));
        }
        if !self.bit_error_rate.is_finite()
            || self.bit_error_rate < 0.0
            || self.bit_error_rate > 1.0
        {
            return Err(MadiRouterError::InvalidBitErrorRate(format!(
                "实测误码率 {} 超出 [0.0, 1.0] 范围",
                self.bit_error_rate
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameSyncTransition {
    pub link_id: String,
    pub previous_state: FrameSyncState,
    pub current_state: FrameSyncState,
    pub health: FiberLinkHealth,
    pub slip_detected: bool,
    pub note_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FiberLinkMonitor {
    pub link_id: String,
    pub role: FiberRole,
    pub physical_layer: MadiPhysicalLayer,
    pub state: FrameSyncState,
    pub health: FiberLinkHealth,
    pub consecutive_good_frames: u32,
    pub consecutive_bad_frames: u32,
    pub total_slips: u64,
    pub total_parity_errors: u64,
    pub total_code_violations: u64,
    pub last_optical_rx_dbm: f64,
    pub last_clock_offset_ppm: f64,
    pub last_bit_error_rate: f64,
    pub last_timestamp_ms: Option<u64>,
    pub holdover_since_ms: Option<u64>,
    pub last_frame_counter: Option<u64>,
}

impl FiberLinkMonitor {
    pub fn new(
        link_id: &str,
        role: FiberRole,
        physical_layer: MadiPhysicalLayer,
    ) -> Result<Self, MadiRouterError> {
        let trimmed = link_id.trim();
        if trimmed.is_empty() {
            return Err(MadiRouterError::EmptyIdentifier("光纤链路标识".to_string()));
        }
        Ok(Self {
            link_id: trimmed.to_string(),
            role,
            physical_layer,
            state: FrameSyncState::Unlocked,
            health: FiberLinkHealth::LossOfSignal,
            consecutive_good_frames: 0,
            consecutive_bad_frames: 0,
            total_slips: 0,
            total_parity_errors: 0,
            total_code_violations: 0,
            last_optical_rx_dbm: -60.0,
            last_clock_offset_ppm: 0.0,
            last_bit_error_rate: 0.0,
            last_timestamp_ms: None,
            holdover_since_ms: None,
            last_frame_counter: None,
        })
    }

    pub fn ingest_telemetry(
        &mut self,
        sample: &FiberLinkTelemetry,
        policy: &FrameSyncPolicy,
    ) -> Result<FrameSyncTransition, MadiRouterError> {
        sample.validate()?;
        policy.validate()?;

        if let Some(prev_ts) = self.last_timestamp_ms
            && sample.timestamp_ms < prev_ts
        {
            return Err(MadiRouterError::InvalidTimestamp {
                current_ms: sample.timestamp_ms,
                previous_ms: prev_ts,
            });
        }

        let previous_state = self.state;
        self.last_timestamp_ms = Some(sample.timestamp_ms);
        self.last_optical_rx_dbm = sample.optical_rx_dbm;
        self.last_clock_offset_ppm = sample.clock_offset_ppm;
        self.last_bit_error_rate = sample.bit_error_rate;
        self.total_parity_errors = self
            .total_parity_errors
            .saturating_add(u64::from(sample.parity_errors));
        self.total_code_violations = self
            .total_code_violations
            .saturating_add(u64::from(sample.code_violations_4b5b));

        let slip_detected = if let Some(prev_fc) = self.last_frame_counter {
            sample.sync_symbol_detected && sample.frame_counter <= prev_fc
        } else {
            false
        };
        self.last_frame_counter = Some(sample.frame_counter);

        let rx_min = self.physical_layer.nominal_rx_min_dbm();
        let rx_max = self.physical_layer.nominal_rx_max_dbm();
        let rx_warn = self.physical_layer.warning_rx_dbm();

        let signal_present = sample.optical_rx_dbm >= rx_min && sample.optical_rx_dbm <= rx_max;
        let optical_degraded =
            sample.optical_rx_dbm < rx_warn || sample.bit_error_rate > policy.max_ber_threshold;
        let clock_degraded = sample.clock_offset_ppm.abs() > policy.max_ppm_deviation;

        self.health = if !signal_present {
            FiberLinkHealth::LossOfSignal
        } else if !sample.sync_symbol_detected {
            FiberLinkHealth::LossOfSync
        } else if clock_degraded {
            FiberLinkHealth::DegradedClock
        } else if optical_degraded {
            FiberLinkHealth::DegradedOptical
        } else {
            FiberLinkHealth::Optimal
        };

        let frame_valid = signal_present
            && sample.sync_symbol_detected
            && !clock_degraded
            && sample.bit_error_rate <= policy.max_ber_threshold
            && sample.code_violations_4b5b == 0
            && !slip_detected;

        let note_zh = if slip_detected {
            self.total_slips = self.total_slips.saturating_add(1);
            self.consecutive_good_frames = 0;
            self.consecutive_bad_frames = self.consecutive_bad_frames.saturating_add(1);
            self.holdover_since_ms = None;
            if policy.auto_slip_recovery {
                self.state = FrameSyncState::HuntingSyncSymbol;
                "检测到帧序号滑步，已触发自动重同步".to_string()
            } else {
                self.state = FrameSyncState::SlipFault;
                "检测到帧序号滑步，已进入帧滑步故障态".to_string()
            }
        } else if frame_valid {
            self.consecutive_good_frames = self.consecutive_good_frames.saturating_add(1);
            self.consecutive_bad_frames = 0;
            self.holdover_since_ms = None;
            match self.state {
                FrameSyncState::Unlocked | FrameSyncState::SlipFault => {
                    if self.consecutive_good_frames >= policy.lock_confirm_frames {
                        self.state = FrameSyncState::Locked;
                        "同步符号连续有效，已完成帧锁定".to_string()
                    } else {
                        self.state = FrameSyncState::HuntingSyncSymbol;
                        "已捕获有效光信号，开始同步符号搜捕".to_string()
                    }
                }
                FrameSyncState::HuntingSyncSymbol => {
                    if self.consecutive_good_frames >= policy.lock_confirm_frames {
                        self.state = FrameSyncState::Locked;
                        "连续有效帧达标，帧同步已稳定锁定".to_string()
                    } else {
                        self.state = FrameSyncState::ConfirmingLock;
                        "同步符号稳定，进入锁定确认阶段".to_string()
                    }
                }
                FrameSyncState::ConfirmingLock | FrameSyncState::Holdover => {
                    if self.consecutive_good_frames >= policy.lock_confirm_frames {
                        self.state = FrameSyncState::Locked;
                        "帧同步已恢复并稳定锁定".to_string()
                    } else {
                        "持续累积有效帧以确认锁定".to_string()
                    }
                }
                FrameSyncState::Locked => "帧同步保持稳定锁定".to_string(),
            }
        } else {
            self.consecutive_good_frames = 0;
            self.consecutive_bad_frames = self.consecutive_bad_frames.saturating_add(1);
            match self.state {
                FrameSyncState::Locked => {
                    if self.consecutive_bad_frames >= policy.unlock_loss_frames {
                        self.state = FrameSyncState::Unlocked;
                        self.holdover_since_ms = None;
                        "连续异常帧达到失锁阈值，链路已失锁".to_string()
                    } else {
                        self.state = FrameSyncState::Holdover;
                        self.holdover_since_ms = Some(sample.timestamp_ms);
                        "链路瞬态异常，进入短时时钟保持模式".to_string()
                    }
                }
                FrameSyncState::Holdover => {
                    let holdover_elapsed = self
                        .holdover_since_ms
                        .map(|start| sample.timestamp_ms.saturating_sub(start))
                        .unwrap_or(0);
                    if self.consecutive_bad_frames >= policy.unlock_loss_frames
                        || holdover_elapsed > policy.holdover_max_ms
                    {
                        self.state = FrameSyncState::Unlocked;
                        self.holdover_since_ms = None;
                        "保持模式超时或连续失步，链路转为未锁定".to_string()
                    } else {
                        "链路维持短时保持模式等待恢复".to_string()
                    }
                }
                FrameSyncState::HuntingSyncSymbol | FrameSyncState::ConfirmingLock => {
                    self.state = FrameSyncState::Unlocked;
                    self.holdover_since_ms = None;
                    "锁定确认阶段中断，退回未锁定状态".to_string()
                }
                FrameSyncState::Unlocked | FrameSyncState::SlipFault => {
                    "链路保持异常未锁定状态".to_string()
                }
            }
        };

        Ok(FrameSyncTransition {
            link_id: self.link_id.clone(),
            previous_state,
            current_state: self.state,
            health: self.health,
            slip_detected,
            note_zh,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RedundancyMode {
    ActiveStandbyAuto,
    ActiveStandbyManual,
    HitlessSeamlessAlign,
    PrimaryOnlyForced,
    SecondaryOnlyForced,
}

impl RedundancyMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ActiveStandbyAuto => "主备自动倒换",
            Self::ActiveStandbyManual => "主备人工倒换",
            Self::HitlessSeamlessAlign => "双光纤采样对齐无损倒换",
            Self::PrimaryOnlyForced => "强制仅主光纤",
            Self::SecondaryOnlyForced => "强制仅备光纤",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FailoverTrigger {
    LossOfSignal,
    LossOfFrameSync,
    OpticalPowerBelowThreshold,
    ClockDriftExceeded,
    ManualOperatorCommand,
    RevertiveAutoRestore,
}

impl FailoverTrigger {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LossOfSignal => "光信号丢失触发",
            Self::LossOfFrameSync => "帧同步失锁触发",
            Self::OpticalPowerBelowThreshold => "光功率或误码率劣化触发",
            Self::ClockDriftExceeded => "时钟频偏超限触发",
            Self::ManualOperatorCommand => "运维人工指令切换",
            Self::RevertiveAutoRestore => "主光纤稳定后自动回切",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HitlessAlignmentState {
    pub primary_delay_samples: u32,
    pub secondary_delay_samples: u32,
    pub measured_skew_samples: i32,
    pub max_skew_samples: u32,
    pub compensation_applied_samples: u32,
    pub is_sample_aligned: bool,
    pub crossfade_samples: u16,
}

impl HitlessAlignmentState {
    pub fn new(
        max_skew_samples: u32,
        fallback_crossfade_samples: u16,
    ) -> Result<Self, MadiRouterError> {
        if max_skew_samples == 0 || max_skew_samples > MAX_CHANNEL_DELAY_SAMPLES {
            return Err(MadiRouterError::InvalidSkewLimitSamples(max_skew_samples));
        }
        Ok(Self {
            primary_delay_samples: 0,
            secondary_delay_samples: 0,
            measured_skew_samples: 0,
            max_skew_samples,
            compensation_applied_samples: 0,
            is_sample_aligned: false,
            crossfade_samples: fallback_crossfade_samples,
        })
    }

    pub fn update_alignment(
        &mut self,
        measured_skew_samples: i32,
        both_locked: bool,
        fallback_crossfade_samples: u16,
    ) {
        self.measured_skew_samples = measured_skew_samples;
        let abs_skew = measured_skew_samples.unsigned_abs();
        if both_locked && abs_skew <= self.max_skew_samples {
            if measured_skew_samples >= 0 {
                self.primary_delay_samples = abs_skew;
                self.secondary_delay_samples = 0;
            } else {
                self.primary_delay_samples = 0;
                self.secondary_delay_samples = abs_skew;
            }
            self.compensation_applied_samples = abs_skew;
            self.is_sample_aligned = true;
            self.crossfade_samples = 0;
        } else {
            self.primary_delay_samples = 0;
            self.secondary_delay_samples = 0;
            self.compensation_applied_samples = 0;
            self.is_sample_aligned = false;
            self.crossfade_samples = fallback_crossfade_samples;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RedundancyPolicy {
    pub mode: RedundancyMode,
    pub revertive: bool,
    pub revertive_wait_to_restore_ms: u64,
    pub switchover_cooldown_ms: u64,
    pub max_skew_samples: u32,
    pub fallback_crossfade_samples: u16,
    pub allow_degraded_switchover: bool,
}

impl RedundancyPolicy {
    pub fn hitless_default() -> Self {
        Self {
            mode: RedundancyMode::HitlessSeamlessAlign,
            revertive: true,
            revertive_wait_to_restore_ms: 5_000,
            switchover_cooldown_ms: 1_000,
            max_skew_samples: 256,
            fallback_crossfade_samples: 32,
            allow_degraded_switchover: true,
        }
    }

    pub fn validate(&self) -> Result<(), MadiRouterError> {
        if self.max_skew_samples == 0 || self.max_skew_samples > MAX_CHANNEL_DELAY_SAMPLES {
            return Err(MadiRouterError::InvalidSkewLimitSamples(
                self.max_skew_samples,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchoverRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub from_role: FiberRole,
    pub to_role: FiberRole,
    pub trigger: FailoverTrigger,
    pub hitless_aligned: bool,
    pub skew_samples: i32,
    pub crossfade_samples: u16,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DualFiberPair {
    pub pair_id: String,
    pub primary: FiberLinkMonitor,
    pub secondary: FiberLinkMonitor,
    pub active_role: FiberRole,
    pub policy: RedundancyPolicy,
    pub alignment: HitlessAlignmentState,
    pub manual_lockout: bool,
    pub last_switchover_ms: Option<u64>,
    pub primary_healthy_since_ms: Option<u64>,
    pub switchover_history: Vec<SwitchoverRecord>,
    next_switchover_seq: u64,
}

impl DualFiberPair {
    pub fn new(
        pair_id: &str,
        primary_link_id: &str,
        secondary_link_id: &str,
        physical_layer: MadiPhysicalLayer,
        policy: RedundancyPolicy,
    ) -> Result<Self, MadiRouterError> {
        let trimmed_pair = pair_id.trim();
        if trimmed_pair.is_empty() {
            return Err(MadiRouterError::EmptyIdentifier(
                "冗余光纤对标识".to_string(),
            ));
        }
        policy.validate()?;
        if primary_link_id.trim() == secondary_link_id.trim() {
            return Err(MadiRouterError::SameFiberEndpoints(
                primary_link_id.trim().to_string(),
            ));
        }
        let primary = FiberLinkMonitor::new(primary_link_id, FiberRole::Primary, physical_layer)?;
        let secondary =
            FiberLinkMonitor::new(secondary_link_id, FiberRole::Secondary, physical_layer)?;
        let alignment =
            HitlessAlignmentState::new(policy.max_skew_samples, policy.fallback_crossfade_samples)?;
        let active_role = match policy.mode {
            RedundancyMode::SecondaryOnlyForced => FiberRole::Secondary,
            _ => FiberRole::Primary,
        };
        Ok(Self {
            pair_id: trimmed_pair.to_string(),
            primary,
            secondary,
            active_role,
            policy,
            alignment,
            manual_lockout: false,
            last_switchover_ms: None,
            primary_healthy_since_ms: None,
            switchover_history: Vec::new(),
            next_switchover_seq: 1,
        })
    }

    pub fn active_monitor(&self) -> &FiberLinkMonitor {
        match self.active_role {
            FiberRole::Primary => &self.primary,
            FiberRole::Secondary => &self.secondary,
        }
    }

    pub fn standby_monitor(&self) -> &FiberLinkMonitor {
        match self.active_role {
            FiberRole::Primary => &self.secondary,
            FiberRole::Secondary => &self.primary,
        }
    }

    pub fn set_manual_lockout(&mut self, locked: bool) {
        self.manual_lockout = locked;
    }

    pub fn manual_switchover(
        &mut self,
        target: FiberRole,
        now_ms: u64,
        reason_zh: &str,
    ) -> Result<SwitchoverRecord, MadiRouterError> {
        if self.manual_lockout {
            return Err(MadiRouterError::ManualLockoutActive(self.pair_id.clone()));
        }
        let target_monitor = match target {
            FiberRole::Primary => &self.primary,
            FiberRole::Secondary => &self.secondary,
        };
        if !target_monitor.state.is_usable_for_audio() {
            return Err(MadiRouterError::BothFibersUnavailable(format!(
                "{}（目标{}未锁定）",
                self.pair_id,
                target.label_zh()
            )));
        }
        let note = if reason_zh.trim().is_empty() {
            "运维人工指令切换主备光纤".to_string()
        } else {
            reason_zh.trim().to_string()
        };
        Ok(self.commit_switchover(target, now_ms, FailoverTrigger::ManualOperatorCommand, note))
    }

    pub fn evaluate_redundancy(
        &mut self,
        now_ms: u64,
        measured_skew_samples: i32,
    ) -> Result<Option<SwitchoverRecord>, MadiRouterError> {
        let both_locked = self.primary.state == FrameSyncState::Locked
            && self.secondary.state == FrameSyncState::Locked;
        self.alignment.update_alignment(
            measured_skew_samples,
            both_locked,
            self.policy.fallback_crossfade_samples,
        );

        if self.primary.state == FrameSyncState::Locked && self.primary.health.is_healthy() {
            if self.primary_healthy_since_ms.is_none() {
                self.primary_healthy_since_ms = Some(now_ms);
            }
        } else {
            self.primary_healthy_since_ms = None;
        }

        if self.manual_lockout {
            return Ok(None);
        }

        match self.policy.mode {
            RedundancyMode::ActiveStandbyManual
            | RedundancyMode::PrimaryOnlyForced
            | RedundancyMode::SecondaryOnlyForced => return Ok(None),
            RedundancyMode::ActiveStandbyAuto | RedundancyMode::HitlessSeamlessAlign => {}
        }

        let active = self.active_monitor();
        let standby = self.standby_monitor();

        let active_failed = !active.state.is_usable_for_audio() || active.health.is_failed();
        let active_degraded = self.policy.allow_degraded_switchover && active.health.is_degraded();
        let standby_ready = standby.state == FrameSyncState::Locked && standby.health.is_healthy();
        let standby_usable = standby.state.is_usable_for_audio() && !standby.health.is_failed();

        let active_acquiring = matches!(
            active.state,
            FrameSyncState::HuntingSyncSymbol | FrameSyncState::ConfirmingLock
        ) && !active.health.is_failed();
        let standby_acquiring = matches!(
            standby.state,
            FrameSyncState::HuntingSyncSymbol | FrameSyncState::ConfirmingLock
        ) && !standby.health.is_failed();

        if active_failed && !standby_usable {
            if active_acquiring || standby_acquiring {
                return Ok(None);
            }
            return Err(MadiRouterError::BothFibersUnavailable(self.pair_id.clone()));
        }

        if active_failed && standby_usable {
            let trigger = match active.health {
                FiberLinkHealth::LossOfSignal => FailoverTrigger::LossOfSignal,
                FiberLinkHealth::LossOfSync => FailoverTrigger::LossOfFrameSync,
                FiberLinkHealth::DegradedClock => FailoverTrigger::ClockDriftExceeded,
                _ => FailoverTrigger::LossOfFrameSync,
            };
            let target = self.active_role.opposite();
            let reason = format!(
                "{}异常（{}），自动倒换至{}",
                self.active_role.label_zh(),
                active.health.label_zh(),
                target.label_zh()
            );
            return Ok(Some(
                self.commit_switchover(target, now_ms, trigger, reason),
            ));
        }

        if let Some(last_sw) = self.last_switchover_ms {
            let elapsed = now_ms.saturating_sub(last_sw);
            if elapsed < self.policy.switchover_cooldown_ms {
                return Ok(None);
            }
        }

        if active_degraded && standby_ready {
            let trigger = match active.health {
                FiberLinkHealth::DegradedClock => FailoverTrigger::ClockDriftExceeded,
                _ => FailoverTrigger::OpticalPowerBelowThreshold,
            };
            let target = self.active_role.opposite();
            let reason = format!(
                "{}信号劣化（{}），自动切换至健康{}",
                self.active_role.label_zh(),
                active.health.label_zh(),
                target.label_zh()
            );
            return Ok(Some(
                self.commit_switchover(target, now_ms, trigger, reason),
            ));
        }

        if self.policy.revertive
            && self.active_role == FiberRole::Secondary
            && let Some(healthy_since) = self.primary_healthy_since_ms
            && now_ms.saturating_sub(healthy_since) >= self.policy.revertive_wait_to_restore_ms
        {
            let reason = "主光纤恢复稳定且达到回切等待时长，自动回切至主光纤".to_string();
            return Ok(Some(self.commit_switchover(
                FiberRole::Primary,
                now_ms,
                FailoverTrigger::RevertiveAutoRestore,
                reason,
            )));
        }

        Ok(None)
    }

    fn commit_switchover(
        &mut self,
        target: FiberRole,
        now_ms: u64,
        trigger: FailoverTrigger,
        reason_zh: String,
    ) -> SwitchoverRecord {
        let from_role = self.active_role;
        self.active_role = target;
        self.last_switchover_ms = Some(now_ms);
        let hitless_aligned = self.policy.mode == RedundancyMode::HitlessSeamlessAlign
            && self.alignment.is_sample_aligned;
        let record = SwitchoverRecord {
            seq: self.next_switchover_seq,
            timestamp_ms: now_ms,
            from_role,
            to_role: target,
            trigger,
            hitless_aligned,
            skew_samples: self.alignment.measured_skew_samples,
            crossfade_samples: if hitless_aligned {
                0
            } else {
                self.alignment.crossfade_samples
            },
            reason_zh,
        };
        self.next_switchover_seq = self.next_switchover_seq.saturating_add(1);
        if self.switchover_history.len() >= MAX_SWITCHOVER_HISTORY {
            self.switchover_history.remove(0);
        }
        self.switchover_history.push(record.clone());
        record
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRoute {
    pub src_channel: u8,
    pub dst_channel: u8,
    pub gain_db_tenths: i16,
    pub polarity_invert: bool,
    pub muted: bool,
    pub delay_samples: u32,
    pub label: String,
}

impl ChannelRoute {
    pub fn new(src_channel: u8, dst_channel: u8, label: &str) -> Self {
        Self {
            src_channel,
            dst_channel,
            gain_db_tenths: 0,
            polarity_invert: false,
            muted: false,
            delay_samples: 0,
            label: label.trim().to_string(),
        }
    }

    pub fn validate(&self, max_channels: u8) -> Result<(), MadiRouterError> {
        if self.src_channel == 0 || self.src_channel > max_channels {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: self.src_channel,
                max_channels,
            });
        }
        if self.dst_channel == 0 || self.dst_channel > max_channels {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: self.dst_channel,
                max_channels,
            });
        }
        if self.gain_db_tenths < MIN_GAIN_DB_TENTHS || self.gain_db_tenths > MAX_GAIN_DB_TENTHS {
            return Err(MadiRouterError::InvalidGainDbTenths {
                gain_db_tenths: self.gain_db_tenths,
                min_db_tenths: MIN_GAIN_DB_TENTHS,
                max_db_tenths: MAX_GAIN_DB_TENTHS,
            });
        }
        if self.delay_samples > MAX_CHANNEL_DELAY_SAMPLES {
            return Err(MadiRouterError::InvalidDelaySamples {
                delay: self.delay_samples,
                max_delay: MAX_CHANNEL_DELAY_SAMPLES,
            });
        }
        Ok(())
    }

    pub fn linear_gain(&self) -> f64 {
        let db = f64::from(self.gain_db_tenths) / 10.0;
        10.0_f64.powf(db / 20.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelGroup {
    pub group_id: String,
    pub channels: BTreeSet<u8>,
    pub stereo_linked: bool,
    pub solo_safe: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiCrosspointRouter {
    pub frame_spec: MadiFrameSpec,
    pub routes_by_dst: BTreeMap<u8, ChannelRoute>,
    pub groups: BTreeMap<String, ChannelGroup>,
    pub salvo_presets: BTreeMap<String, BTreeMap<u8, ChannelRoute>>,
}

impl MadiCrosspointRouter {
    pub fn new(frame_spec: MadiFrameSpec) -> Self {
        Self {
            frame_spec,
            routes_by_dst: BTreeMap::new(),
            groups: BTreeMap::new(),
            salvo_presets: BTreeMap::new(),
        }
    }

    pub fn capacity(&self) -> u8 {
        self.frame_spec.effective_channels()
    }

    pub fn set_route(
        &mut self,
        route: ChannelRoute,
    ) -> Result<Option<ChannelRoute>, MadiRouterError> {
        let max_ch = self.capacity();
        route.validate(max_ch)?;
        Ok(self.routes_by_dst.insert(route.dst_channel, route))
    }

    pub fn clear_route(&mut self, dst_channel: u8) -> Result<ChannelRoute, MadiRouterError> {
        let max_ch = self.capacity();
        if dst_channel == 0 || dst_channel > max_ch {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: dst_channel,
                max_channels: max_ch,
            });
        }
        self.routes_by_dst
            .remove(&dst_channel)
            .ok_or(MadiRouterError::RouteNotFound(dst_channel))
    }

    pub fn patch_1to1_range(
        &mut self,
        src_start: u8,
        dst_start: u8,
        count: u8,
        label_prefix: &str,
    ) -> Result<u8, MadiRouterError> {
        let max_ch = self.capacity();
        if count == 0 {
            return Err(MadiRouterError::InvalidChannelRange {
                start: src_start,
                end: src_start,
                max_channels: max_ch,
            });
        }
        let src_end = src_start.saturating_add(count).saturating_sub(1);
        let dst_end = dst_start.saturating_add(count).saturating_sub(1);
        if src_start == 0 || src_end > max_ch {
            return Err(MadiRouterError::InvalidChannelRange {
                start: src_start,
                end: src_end,
                max_channels: max_ch,
            });
        }
        if dst_start == 0 || dst_end > max_ch {
            return Err(MadiRouterError::InvalidChannelRange {
                start: dst_start,
                end: dst_end,
                max_channels: max_ch,
            });
        }
        for offset in 0..count {
            let s = src_start + offset;
            let d = dst_start + offset;
            let label = format!("{label_prefix}-{d:02}");
            self.set_route(ChannelRoute::new(s, d, &label))?;
        }
        Ok(count)
    }

    pub fn fanout_source(
        &mut self,
        src_channel: u8,
        dst_channels: &[u8],
        label: &str,
    ) -> Result<usize, MadiRouterError> {
        let max_ch = self.capacity();
        if src_channel == 0 || src_channel > max_ch {
            return Err(MadiRouterError::InvalidChannelIndex {
                channel: src_channel,
                max_channels: max_ch,
            });
        }
        for &dst in dst_channels {
            if dst == 0 || dst > max_ch {
                return Err(MadiRouterError::InvalidChannelIndex {
                    channel: dst,
                    max_channels: max_ch,
                });
            }
        }
        for &dst in dst_channels {
            self.set_route(ChannelRoute::new(src_channel, dst, label))?;
        }
        Ok(dst_channels.len())
    }

    pub fn set_channel_mute(
        &mut self,
        dst_channel: u8,
        muted: bool,
    ) -> Result<(), MadiRouterError> {
        let route = self
            .routes_by_dst
            .get_mut(&dst_channel)
            .ok_or(MadiRouterError::RouteNotFound(dst_channel))?;
        route.muted = muted;
        Ok(())
    }

    pub fn set_channel_delay(
        &mut self,
        dst_channel: u8,
        delay_samples: u32,
    ) -> Result<(), MadiRouterError> {
        if delay_samples > MAX_CHANNEL_DELAY_SAMPLES {
            return Err(MadiRouterError::InvalidDelaySamples {
                delay: delay_samples,
                max_delay: MAX_CHANNEL_DELAY_SAMPLES,
            });
        }
        let route = self
            .routes_by_dst
            .get_mut(&dst_channel)
            .ok_or(MadiRouterError::RouteNotFound(dst_channel))?;
        route.delay_samples = delay_samples;
        Ok(())
    }

    pub fn register_group(
        &mut self,
        group_id: &str,
        channels: BTreeSet<u8>,
        stereo_linked: bool,
        solo_safe: bool,
    ) -> Result<(), MadiRouterError> {
        let trimmed = group_id.trim();
        if trimmed.is_empty() {
            return Err(MadiRouterError::EmptyIdentifier("通道编组标识".to_string()));
        }
        if self.groups.contains_key(trimmed) {
            return Err(MadiRouterError::MatrixGroupAlreadyExists(
                trimmed.to_string(),
            ));
        }
        let max_ch = self.capacity();
        for &ch in &channels {
            if ch == 0 || ch > max_ch {
                return Err(MadiRouterError::InvalidChannelIndex {
                    channel: ch,
                    max_channels: max_ch,
                });
            }
        }
        self.groups.insert(
            trimmed.to_string(),
            ChannelGroup {
                group_id: trimmed.to_string(),
                channels,
                stereo_linked,
                solo_safe,
            },
        );
        Ok(())
    }

    pub fn mute_group(&mut self, group_id: &str, muted: bool) -> Result<usize, MadiRouterError> {
        let channels = self
            .groups
            .get(group_id)
            .ok_or_else(|| MadiRouterError::MatrixGroupNotFound(group_id.to_string()))?
            .channels
            .clone();
        let mut updated = 0usize;
        for ch in channels {
            if let Some(route) = self.routes_by_dst.get_mut(&ch) {
                route.muted = muted;
                updated = updated.saturating_add(1);
            }
        }
        Ok(updated)
    }

    pub fn save_salvo(&mut self, name: &str) -> Result<usize, MadiRouterError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MadiRouterError::EmptyIdentifier("路由快照名称".to_string()));
        }
        let count = self.routes_by_dst.len();
        self.salvo_presets
            .insert(trimmed.to_string(), self.routes_by_dst.clone());
        Ok(count)
    }

    pub fn recall_salvo(&mut self, name: &str) -> Result<usize, MadiRouterError> {
        let preset = self
            .salvo_presets
            .get(name)
            .ok_or_else(|| MadiRouterError::SalvoNotFound(name.to_string()))?
            .clone();
        let max_ch = self.capacity();
        for route in preset.values() {
            route.validate(max_ch)?;
        }
        let count = preset.len();
        self.routes_by_dst = preset;
        Ok(count)
    }

    pub fn detect_unrouted_destinations(&self) -> Vec<u8> {
        let max_ch = self.capacity();
        let mut unrouted = Vec::new();
        for ch in 1..=max_ch {
            if !self.routes_by_dst.contains_key(&ch) {
                unrouted.push(ch);
            }
        }
        unrouted
    }

    pub fn fanout_map(&self) -> BTreeMap<u8, BTreeSet<u8>> {
        let mut map: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        for route in self.routes_by_dst.values() {
            map.entry(route.src_channel)
                .or_default()
                .insert(route.dst_channel);
        }
        map
    }

    pub fn route_frame_samples(&self, input: &[i32; 64]) -> [i32; 64] {
        let mut output = [0i32; 64];
        for route in self.routes_by_dst.values() {
            if route.muted {
                continue;
            }
            let src_idx = usize::from(route.src_channel.saturating_sub(1));
            let dst_idx = usize::from(route.dst_channel.saturating_sub(1));
            if src_idx < 64 && dst_idx < 64 {
                let raw = input[src_idx].clamp(PCM24_MIN, PCM24_MAX);
                let scaled = if route.gain_db_tenths == 0 {
                    f64::from(raw)
                } else {
                    f64::from(raw) * route.linear_gain()
                };
                let inverted = if route.polarity_invert {
                    -scaled
                } else {
                    scaled
                };
                let quantized = inverted
                    .round()
                    .clamp(f64::from(PCM24_MIN), f64::from(PCM24_MAX));
                output[dst_idx] = quantized as i32;
            }
        }
        output
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiRouterSnapshot {
    pub pair_id: String,
    pub sample_rate: MadiSampleRate,
    pub channel_format: MadiChannelFormat,
    pub frame_mode: MadiFrameMode,
    pub clock_source: ClockSyncSource,
    pub active_role: FiberRole,
    pub primary_state: FrameSyncState,
    pub secondary_state: FrameSyncState,
    pub hitless_aligned: bool,
    pub routes_by_dst: BTreeMap<u8, ChannelRoute>,
    pub checksum_fnv1a64: u64,
}

impl MadiRouterSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_bytes(hash, self.pair_id.as_bytes());
        hash = fnv1a_update_u64(hash, u64::from(self.sample_rate.hz()));
        hash = fnv1a_update_u64(hash, u64::from(self.channel_format.base_channels()));
        hash = fnv1a_update_u64(
            hash,
            match self.frame_mode {
                MadiFrameMode::Frame48kLegacySmux => 1,
                MadiFrameMode::Frame96kNative => 2,
            },
        );
        hash = fnv1a_update_u64(
            hash,
            match self.active_role {
                FiberRole::Primary => 1,
                FiberRole::Secondary => 2,
            },
        );
        hash = fnv1a_update_u64(hash, u64::from(self.hitless_aligned));
        for (dst, route) in &self.routes_by_dst {
            hash = fnv1a_update_u64(hash, u64::from(*dst));
            hash = fnv1a_update_u64(hash, u64::from(route.src_channel));
            hash = fnv1a_update_u64(hash, route.gain_db_tenths as u16 as u64);
            hash = fnv1a_update_u64(hash, u64::from(route.polarity_invert));
            hash = fnv1a_update_u64(hash, u64::from(route.muted));
            hash = fnv1a_update_u64(hash, u64::from(route.delay_samples));
            hash = fnv1a_update_bytes(hash, route.label.as_bytes());
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), MadiRouterError> {
        let actual = self.compute_checksum();
        if actual != self.checksum_fnv1a64 {
            return Err(MadiRouterError::SnapshotIntegrityMismatch {
                recorded: self.checksum_fnv1a64,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub active_role_changed: bool,
    pub added_routes: BTreeSet<u8>,
    pub removed_routes: BTreeSet<u8>,
    pub modified_routes: BTreeSet<u8>,
}

pub fn diff_snapshots(before: &MadiRouterSnapshot, after: &MadiRouterSnapshot) -> SnapshotDiff {
    let mut added_routes = BTreeSet::new();
    let mut removed_routes = BTreeSet::new();
    let mut modified_routes = BTreeSet::new();

    for (dst, route) in &after.routes_by_dst {
        match before.routes_by_dst.get(dst) {
            None => {
                added_routes.insert(*dst);
            }
            Some(old_route) if old_route != route => {
                modified_routes.insert(*dst);
            }
            Some(_) => {}
        }
    }
    for dst in before.routes_by_dst.keys() {
        if !after.routes_by_dst.contains_key(dst) {
            removed_routes.insert(*dst);
        }
    }

    SnapshotDiff {
        active_role_changed: before.active_role != after.active_role,
        added_routes,
        removed_routes,
        modified_routes,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiAuditReport {
    pub pair_id: String,
    pub effective_channels: u8,
    pub active_role: FiberRole,
    pub primary_state: FrameSyncState,
    pub secondary_state: FrameSyncState,
    pub hitless_ready: bool,
    pub active_routes_count: usize,
    pub muted_routes_count: usize,
    pub total_switchovers: usize,
    pub total_slips: u64,
    pub compliance_score_bps: u16,
    pub findings_zh: Vec<String>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MadiLinkRouterSpec {
    pub pair: DualFiberPair,
    pub router: MadiCrosspointRouter,
    pub clock_source: ClockSyncSource,
    pub sync_policy: FrameSyncPolicy,
}

impl MadiLinkRouterSpec {
    pub fn new(
        pair: DualFiberPair,
        frame_spec: MadiFrameSpec,
        clock_source: ClockSyncSource,
        sync_policy: FrameSyncPolicy,
    ) -> Result<Self, MadiRouterError> {
        sync_policy.validate()?;
        Ok(Self {
            pair,
            router: MadiCrosspointRouter::new(frame_spec),
            clock_source,
            sync_policy,
        })
    }

    pub fn ingest_pair_telemetry(
        &mut self,
        primary_sample: &FiberLinkTelemetry,
        secondary_sample: &FiberLinkTelemetry,
        measured_skew_samples: i32,
    ) -> Result<
        (
            FrameSyncTransition,
            FrameSyncTransition,
            Option<SwitchoverRecord>,
        ),
        MadiRouterError,
    > {
        let p_tr = self
            .pair
            .primary
            .ingest_telemetry(primary_sample, &self.sync_policy)?;
        let s_tr = self
            .pair
            .secondary
            .ingest_telemetry(secondary_sample, &self.sync_policy)?;
        let now_ms = primary_sample
            .timestamp_ms
            .max(secondary_sample.timestamp_ms);
        let sw = self
            .pair
            .evaluate_redundancy(now_ms, measured_skew_samples)?;
        Ok((p_tr, s_tr, sw))
    }

    pub fn capture_snapshot(&self) -> MadiRouterSnapshot {
        let mut snap = MadiRouterSnapshot {
            pair_id: self.pair.pair_id.clone(),
            sample_rate: self.router.frame_spec.sample_rate,
            channel_format: self.router.frame_spec.channel_format,
            frame_mode: self.router.frame_spec.frame_mode,
            clock_source: self.clock_source,
            active_role: self.pair.active_role,
            primary_state: self.pair.primary.state,
            secondary_state: self.pair.secondary.state,
            hitless_aligned: self.pair.alignment.is_sample_aligned,
            routes_by_dst: self.router.routes_by_dst.clone(),
            checksum_fnv1a64: 0,
        };
        snap.checksum_fnv1a64 = snap.compute_checksum();
        snap
    }

    pub fn audit(&self) -> MadiAuditReport {
        let mut findings_zh = Vec::new();
        let mut penalty_bps: u16 = 0;

        if self.pair.primary.state != FrameSyncState::Locked {
            penalty_bps = penalty_bps.saturating_add(2500);
            findings_zh.push(format!(
                "主光纤当前未处于稳定锁定态（{}）",
                self.pair.primary.state.label_zh()
            ));
        }
        if self.pair.secondary.state != FrameSyncState::Locked {
            penalty_bps = penalty_bps.saturating_add(2000);
            findings_zh.push(format!(
                "备光纤当前未处于稳定锁定态（{}）",
                self.pair.secondary.state.label_zh()
            ));
        }
        if self.pair.policy.mode == RedundancyMode::HitlessSeamlessAlign
            && !self.pair.alignment.is_sample_aligned
        {
            penalty_bps = penalty_bps.saturating_add(1500);
            findings_zh.push(format!(
                "双光纤未满足无损采样对齐条件（当前偏斜 {} 采样点，上限 {}）",
                self.pair.alignment.measured_skew_samples, self.pair.alignment.max_skew_samples
            ));
        }

        let total_slips = self
            .pair
            .primary
            .total_slips
            .saturating_add(self.pair.secondary.total_slips);
        if total_slips > 0 {
            let slip_penalty = (total_slips.min(10) as u16).saturating_mul(200);
            penalty_bps = penalty_bps.saturating_add(slip_penalty);
            findings_zh.push(format!("累计检测到 {total_slips} 次帧滑步事件"));
        }

        let muted_routes_count = self
            .router
            .routes_by_dst
            .values()
            .filter(|r| r.muted)
            .count();
        let active_routes_count = self.router.routes_by_dst.len();
        if active_routes_count == 0 {
            penalty_bps = penalty_bps.saturating_add(500);
            findings_zh.push("64 通道交叉点矩阵当前尚未配置任何有效路由".to_string());
        }

        let compliance_score_bps = 10_000u16.saturating_sub(penalty_bps);
        let snap = self.capture_snapshot();

        MadiAuditReport {
            pair_id: self.pair.pair_id.clone(),
            effective_channels: self.router.capacity(),
            active_role: self.pair.active_role,
            primary_state: self.pair.primary.state,
            secondary_state: self.pair.secondary.state,
            hitless_ready: self.pair.alignment.is_sample_aligned,
            active_routes_count,
            muted_routes_count,
            total_switchovers: self.pair.switchover_history.len(),
            total_slips,
            compliance_score_bps,
            findings_zh,
            fingerprint_fnv1a64: snap.checksum_fnv1a64,
        }
    }

    pub fn format_summary_zh(&self) -> String {
        let report = self.audit();
        format!(
            "MADI 冗余光纤对 {}：当前主用={}，有效通道={}，主链={}，备链={}，无损对齐={}，已配路由={}（静音={}），倒换次数={}，合规评分={} bps，指纹=0x{:016x}",
            report.pair_id,
            report.active_role.label_zh(),
            report.effective_channels,
            report.primary_state.label_zh(),
            report.secondary_state.label_zh(),
            if report.hitless_ready { "是" } else { "否" },
            report.active_routes_count,
            report.muted_routes_count,
            report.total_switchovers,
            report.compliance_score_bps,
            report.fingerprint_fnv1a64
        )
    }
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
