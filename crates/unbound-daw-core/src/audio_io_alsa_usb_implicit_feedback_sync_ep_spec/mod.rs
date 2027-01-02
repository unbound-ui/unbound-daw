use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SUPPORTED_RATE_HZ: u32 = 768_000;
const MIN_SUPPORTED_RATE_HZ: u32 = 8_000;
const MAX_ALLOWED_DRIFT_PPM: i32 = 2_000;
const MAX_URB_QUEUE_DEPTH: u32 = 64;
const MIN_URB_QUEUE_DEPTH: u32 = 2;
const Q16_SCALE: u64 = 65_536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaUsbSyncError {
    InvalidEndpointAddress {
        endpoint: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidMicroframeInterval {
        b_interval: u8,
    },
    InvalidChannelLayout {
        channels: u8,
        bytes_per_sample: u8,
    },
    InvalidMaxPacketBytes {
        max_packet_bytes: u16,
    },
    InvalidPeriodFrames {
        period_frames: u32,
    },
    InvalidPeriodCount {
        periods_per_buffer: u32,
    },
    InvalidAlignmentQuantum {
        quantum_frames: u32,
    },
    InvalidThresholdConfig {
        start_periods: u32,
        stop_periods: u32,
        buffer_periods: u32,
    },
    InvalidDriftConfig {
        detail: String,
    },
    DuplicateEndpointRegistration {
        endpoint: u8,
    },
    PlaybackEndpointNotFound {
        endpoint: u8,
    },
    SyncEndpointNotFound {
        endpoint: u8,
    },
    DirectionMismatch {
        endpoint: u8,
        expected_in: bool,
    },
    SyncTypeMismatch {
        endpoint: u8,
    },
    InterfaceAlternateMismatch {
        playback_iface: u8,
        playback_alt: u8,
        sync_iface: u8,
        sync_alt: u8,
    },
    SpeedOrRateMismatch {
        playback_ep: u8,
        sync_ep: u8,
    },
    SyncEndpointAlreadyPaired {
        endpoint: u8,
    },
    UnpairedPlaybackEndpoint {
        endpoint: u8,
    },
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidFeedbackSample {
        detail: String,
    },
    ClockDriftOutOfBounds {
        ppm: i32,
        max_ppm: i32,
    },
    BufferAlignmentViolation {
        frames: u32,
        quantum: u32,
    },
    QueueCapacityExceeded {
        pending: u32,
        capacity: u32,
    },
    InsufficientBufferedFrames {
        available: u32,
        required: u32,
    },
}

impl fmt::Display for AlsaUsbSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpointAddress { endpoint } => {
                write!(f, "无效的 USB 端点地址：0x{endpoint:02X}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "不支持的采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidMicroframeInterval { b_interval } => {
                write!(f, "无效的 USB 等时端点轮询间隔 bInterval：{b_interval}")
            }
            Self::InvalidChannelLayout {
                channels,
                bytes_per_sample,
            } => {
                write!(
                    f,
                    "无效的声道或位深配置：channels={channels}，bytes_per_sample={bytes_per_sample}"
                )
            }
            Self::InvalidMaxPacketBytes { max_packet_bytes } => {
                write!(f, "无效的最大等时包字节数：{max_packet_bytes}")
            }
            Self::InvalidPeriodFrames { period_frames } => {
                write!(f, "无效的 ALSA 周期帧数：{period_frames}")
            }
            Self::InvalidPeriodCount { periods_per_buffer } => {
                write!(f, "无效的缓冲周期数量：{periods_per_buffer}")
            }
            Self::InvalidAlignmentQuantum { quantum_frames } => {
                write!(f, "无效的周期对齐量子帧数：{quantum_frames}")
            }
            Self::InvalidThresholdConfig {
                start_periods,
                stop_periods,
                buffer_periods,
            } => {
                write!(
                    f,
                    "启停阈值配置非法：start={start_periods}，stop={stop_periods}，buffer={buffer_periods}"
                )
            }
            Self::InvalidDriftConfig { detail } => {
                write!(f, "时钟漂移补偿配置非法：{detail}")
            }
            Self::DuplicateEndpointRegistration { endpoint } => {
                write!(f, "USB 端点地址重复注册：0x{endpoint:02X}")
            }
            Self::PlaybackEndpointNotFound { endpoint } => {
                write!(f, "未找到指定的播放输出端点：0x{endpoint:02X}")
            }
            Self::SyncEndpointNotFound { endpoint } => {
                write!(f, "未找到指定的隐式反馈同步端点：0x{endpoint:02X}")
            }
            Self::DirectionMismatch {
                endpoint,
                expected_in,
            } => {
                let expected = if *expected_in { "IN" } else { "OUT" };
                write!(f, "端点 0x{endpoint:02X} 方向不匹配，预期为 {expected}")
            }
            Self::SyncTypeMismatch { endpoint } => {
                write!(f, "端点 0x{endpoint:02X} 的同步属性不兼容隐式反馈配对")
            }
            Self::InterfaceAlternateMismatch {
                playback_iface,
                playback_alt,
                sync_iface,
                sync_alt,
            } => {
                write!(
                    f,
                    "接口或备选设置不一致：播放 ({playback_iface}/{playback_alt})，同步 ({sync_iface}/{sync_alt})"
                )
            }
            Self::SpeedOrRateMismatch {
                playback_ep,
                sync_ep,
            } => {
                write!(
                    f,
                    "播放端点 0x{playback_ep:02X} 与同步端点 0x{sync_ep:02X} 的总线速率或采样率不一致"
                )
            }
            Self::SyncEndpointAlreadyPaired { endpoint } => {
                write!(f, "同步端点 0x{endpoint:02X} 已被其他播放端点配对占用")
            }
            Self::UnpairedPlaybackEndpoint { endpoint } => {
                write!(f, "播放端点 0x{endpoint:02X} 尚未配对隐式反馈同步端点")
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                write!(
                    f,
                    "反馈时间戳非单调递增：上一时刻 {previous_ns} ns，当前时刻 {current_ns} ns"
                )
            }
            Self::InvalidFeedbackSample { detail } => {
                write!(f, "无效的隐式反馈采样数据：{detail}")
            }
            Self::ClockDriftOutOfBounds { ppm, max_ppm } => {
                write!(f, "时钟漂移超出允许范围：{ppm} ppm（上限 ±{max_ppm} ppm）")
            }
            Self::BufferAlignmentViolation { frames, quantum } => {
                write!(f, "缓冲帧数 {frames} 未按量子 {quantum} 对齐")
            }
            Self::QueueCapacityExceeded { pending, capacity } => {
                write!(f, "待处理帧缓冲超限：当前 {pending}，容量 {capacity}")
            }
            Self::InsufficientBufferedFrames {
                available,
                required,
            } => {
                write!(f, "缓冲帧数不足：可用 {available}，需要 {required}")
            }
        }
    }
}

impl std::error::Error for AlsaUsbSyncError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EndpointDirection {
    Out,
    In,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbSyncAttribute {
    None,
    Asynchronous,
    Adaptive,
    Synchronous,
    ImplicitFeedbackData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbIsoSpeed {
    FullSpeed,
    HighSpeed,
    SuperSpeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingSource {
    ExplicitSynchAddress,
    CaptureImplicitFeedback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbAudioEndpointDescriptor {
    pub address: u8,
    pub interface_number: u8,
    pub alternate_setting: u8,
    pub direction: EndpointDirection,
    pub sync_attribute: UsbSyncAttribute,
    pub speed: UsbIsoSpeed,
    pub b_interval: u8,
    pub max_packet_bytes: u16,
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bytes_per_sample: u8,
    pub implicit_fb_assoc: Option<u8>,
}

impl UsbAudioEndpointDescriptor {
    pub fn endpoint_number(&self) -> u8 {
        self.address & 0x0F
    }

    pub fn validate(&self) -> Result<(), AlsaUsbSyncError> {
        let ep_num = self.endpoint_number();
        if ep_num == 0 || ep_num > 15 {
            return Err(AlsaUsbSyncError::InvalidEndpointAddress {
                endpoint: self.address,
            });
        }
        let dir_bit_in = (self.address & 0x80) != 0;
        let expected_in = self.direction == EndpointDirection::In;
        if dir_bit_in != expected_in {
            return Err(AlsaUsbSyncError::DirectionMismatch {
                endpoint: self.address,
                expected_in,
            });
        }
        if self.sample_rate_hz < MIN_SUPPORTED_RATE_HZ
            || self.sample_rate_hz > MAX_SUPPORTED_RATE_HZ
        {
            return Err(AlsaUsbSyncError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.b_interval == 0 || self.b_interval > 16 {
            return Err(AlsaUsbSyncError::InvalidMicroframeInterval {
                b_interval: self.b_interval,
            });
        }
        if self.speed == UsbIsoSpeed::FullSpeed && self.b_interval != 1 {
            return Err(AlsaUsbSyncError::InvalidMicroframeInterval {
                b_interval: self.b_interval,
            });
        }
        if self.channels == 0 || self.bytes_per_sample == 0 || self.bytes_per_sample > 4 {
            return Err(AlsaUsbSyncError::InvalidChannelLayout {
                channels: self.channels,
                bytes_per_sample: self.bytes_per_sample,
            });
        }
        if self.max_packet_bytes == 0 {
            return Err(AlsaUsbSyncError::InvalidMaxPacketBytes {
                max_packet_bytes: self.max_packet_bytes,
            });
        }
        Ok(())
    }

    pub fn service_interval_us(&self) -> Result<u32, AlsaUsbSyncError> {
        self.validate()?;
        let base_us = match self.speed {
            UsbIsoSpeed::FullSpeed => 1_000_u32,
            UsbIsoSpeed::HighSpeed | UsbIsoSpeed::SuperSpeed => 125_u32,
        };
        let shift = u32::from(self.b_interval.saturating_sub(1));
        base_us
            .checked_mul(1_u32.checked_shl(shift).ok_or(
                AlsaUsbSyncError::InvalidMicroframeInterval {
                    b_interval: self.b_interval,
                },
            )?)
            .ok_or(AlsaUsbSyncError::InvalidMicroframeInterval {
                b_interval: self.b_interval,
            })
    }

    pub fn nominal_frames_per_packet_q16_16(&self) -> Result<u64, AlsaUsbSyncError> {
        let interval_us = u64::from(self.service_interval_us()?);
        let numer = u64::from(self.sample_rate_hz)
            .saturating_mul(interval_us)
            .saturating_mul(Q16_SCALE);
        Ok((numer + 500_000) / 1_000_000)
    }

    pub fn frame_bytes(&self) -> u32 {
        u32::from(self.channels) * u32::from(self.bytes_per_sample)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImplicitFeedbackPair {
    pub playback_out_ep: u8,
    pub sync_in_ep: u8,
    pub interface_number: u8,
    pub alternate_setting: u8,
    pub sample_rate_hz: u32,
    pub speed: UsbIsoSpeed,
    pub b_interval: u8,
    pub nominal_q16_16: u64,
    pub min_frames_per_packet: u32,
    pub max_frames_per_packet: u32,
    pub pairing_source: PairingSource,
}

#[derive(Debug, Default, Clone)]
pub struct AlsaUsbPairingRegistry {
    endpoints: BTreeMap<u8, UsbAudioEndpointDescriptor>,
    pairs: BTreeMap<u8, ImplicitFeedbackPair>,
    used_sync_eps: BTreeSet<u8>,
}

impl AlsaUsbPairingRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        desc: UsbAudioEndpointDescriptor,
    ) -> Result<(), AlsaUsbSyncError> {
        desc.validate()?;
        if self.endpoints.contains_key(&desc.address) {
            return Err(AlsaUsbSyncError::DuplicateEndpointRegistration {
                endpoint: desc.address,
            });
        }
        self.endpoints.insert(desc.address, desc);
        Ok(())
    }

    pub fn pair_implicit_feedback(
        &mut self,
        playback_ep: u8,
        sync_ep: u8,
    ) -> Result<ImplicitFeedbackPair, AlsaUsbSyncError> {
        let out_desc = self
            .endpoints
            .get(&playback_ep)
            .ok_or(AlsaUsbSyncError::PlaybackEndpointNotFound {
                endpoint: playback_ep,
            })?
            .clone();
        let in_desc = self
            .endpoints
            .get(&sync_ep)
            .ok_or(AlsaUsbSyncError::SyncEndpointNotFound { endpoint: sync_ep })?
            .clone();

        if out_desc.direction != EndpointDirection::Out {
            return Err(AlsaUsbSyncError::DirectionMismatch {
                endpoint: playback_ep,
                expected_in: false,
            });
        }
        if in_desc.direction != EndpointDirection::In {
            return Err(AlsaUsbSyncError::DirectionMismatch {
                endpoint: sync_ep,
                expected_in: true,
            });
        }
        if out_desc.sync_attribute != UsbSyncAttribute::Asynchronous
            && out_desc.sync_attribute != UsbSyncAttribute::ImplicitFeedbackData
        {
            return Err(AlsaUsbSyncError::SyncTypeMismatch {
                endpoint: playback_ep,
            });
        }
        if in_desc.sync_attribute != UsbSyncAttribute::ImplicitFeedbackData
            && in_desc.sync_attribute != UsbSyncAttribute::Asynchronous
            && in_desc.sync_attribute != UsbSyncAttribute::None
        {
            return Err(AlsaUsbSyncError::SyncTypeMismatch { endpoint: sync_ep });
        }
        if out_desc.interface_number != in_desc.interface_number
            || out_desc.alternate_setting != in_desc.alternate_setting
        {
            return Err(AlsaUsbSyncError::InterfaceAlternateMismatch {
                playback_iface: out_desc.interface_number,
                playback_alt: out_desc.alternate_setting,
                sync_iface: in_desc.interface_number,
                sync_alt: in_desc.alternate_setting,
            });
        }
        if out_desc.speed != in_desc.speed
            || out_desc.sample_rate_hz != in_desc.sample_rate_hz
            || out_desc.b_interval != in_desc.b_interval
        {
            return Err(AlsaUsbSyncError::SpeedOrRateMismatch {
                playback_ep,
                sync_ep,
            });
        }
        if self.used_sync_eps.contains(&sync_ep) {
            return Err(AlsaUsbSyncError::SyncEndpointAlreadyPaired { endpoint: sync_ep });
        }

        let nominal_q16_16 = out_desc.nominal_frames_per_packet_q16_16()?;
        let floor_frames = (nominal_q16_16 / Q16_SCALE) as u32;
        let ceil_frames = nominal_q16_16.div_ceil(Q16_SCALE) as u32;
        let min_frames = floor_frames.saturating_sub(1).max(1);
        let max_frames_from_rate = ceil_frames.saturating_add(1);
        let frame_bytes = out_desc.frame_bytes().max(1);
        let max_frames_from_packet = u32::from(out_desc.max_packet_bytes) / frame_bytes;
        let max_frames_per_packet = max_frames_from_rate.min(max_frames_from_packet.max(1));

        let pairing_source = if out_desc.implicit_fb_assoc == Some(sync_ep) {
            PairingSource::ExplicitSynchAddress
        } else {
            PairingSource::CaptureImplicitFeedback
        };

        let pair = ImplicitFeedbackPair {
            playback_out_ep: playback_ep,
            sync_in_ep: sync_ep,
            interface_number: out_desc.interface_number,
            alternate_setting: out_desc.alternate_setting,
            sample_rate_hz: out_desc.sample_rate_hz,
            speed: out_desc.speed,
            b_interval: out_desc.b_interval,
            nominal_q16_16,
            min_frames_per_packet: min_frames.min(max_frames_per_packet),
            max_frames_per_packet,
            pairing_source,
        };

        self.pairs.insert(playback_ep, pair.clone());
        self.used_sync_eps.insert(sync_ep);
        Ok(pair)
    }

    pub fn auto_pair_all(&mut self) -> Result<Vec<ImplicitFeedbackPair>, AlsaUsbSyncError> {
        let mut results = Vec::new();
        let candidates: Vec<(u8, Option<u8>, u8, u8, UsbIsoSpeed, u32, u8)> = self
            .endpoints
            .values()
            .filter(|desc| {
                desc.direction == EndpointDirection::Out
                    && (desc.sync_attribute == UsbSyncAttribute::Asynchronous
                        || desc.sync_attribute == UsbSyncAttribute::ImplicitFeedbackData)
                    && !self.pairs.contains_key(&desc.address)
            })
            .map(|desc| {
                (
                    desc.address,
                    desc.implicit_fb_assoc,
                    desc.interface_number,
                    desc.alternate_setting,
                    desc.speed,
                    desc.sample_rate_hz,
                    desc.b_interval,
                )
            })
            .collect();

        for (out_ep, explicit_assoc, iface, alt, speed, rate, interval) in candidates {
            let chosen_sync = if let Some(target_in) = explicit_assoc {
                if self.endpoints.contains_key(&target_in)
                    && !self.used_sync_eps.contains(&target_in)
                {
                    Some(target_in)
                } else {
                    None
                }
            } else {
                self.endpoints
                    .values()
                    .find(|in_desc| {
                        in_desc.direction == EndpointDirection::In
                            && !self.used_sync_eps.contains(&in_desc.address)
                            && in_desc.interface_number == iface
                            && in_desc.alternate_setting == alt
                            && in_desc.speed == speed
                            && in_desc.sample_rate_hz == rate
                            && in_desc.b_interval == interval
                            && (in_desc.sync_attribute == UsbSyncAttribute::ImplicitFeedbackData
                                || in_desc.sync_attribute == UsbSyncAttribute::Asynchronous
                                || in_desc.sync_attribute == UsbSyncAttribute::None)
                    })
                    .map(|in_desc| in_desc.address)
            };

            if let Some(in_ep) = chosen_sync {
                results.push(self.pair_implicit_feedback(out_ep, in_ep)?);
            }
        }
        Ok(results)
    }

    pub fn get_pair(&self, playback_ep: u8) -> Option<&ImplicitFeedbackPair> {
        self.pairs.get(&playback_ep)
    }

    pub fn unpair(&mut self, playback_ep: u8) -> Result<(), AlsaUsbSyncError> {
        let removed =
            self.pairs
                .remove(&playback_ep)
                .ok_or(AlsaUsbSyncError::UnpairedPlaybackEndpoint {
                    endpoint: playback_ep,
                })?;
        self.used_sync_eps.remove(&removed.sync_in_ep);
        Ok(())
    }

    pub fn paired_count(&self) -> usize {
        self.pairs.len()
    }

    pub fn registered_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn sync_ep_in_use(&self, sync_ep: u8) -> bool {
        self.used_sync_eps.contains(&sync_ep)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedbackPacketSample {
    pub timestamp_ns: u64,
    pub observed_frames: u32,
    pub packet_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockDriftConfig {
    pub nominal_rate_hz: u32,
    pub max_drift_ppm: i32,
    pub kp_permille: i32,
    pub ki_permille: i32,
    pub ema_alpha_permille: u16,
    pub deadband_ppm: i32,
    pub max_integral_ppm: i64,
}

impl ClockDriftConfig {
    pub fn standard_usb_audio(nominal_rate_hz: u32) -> Self {
        Self {
            nominal_rate_hz,
            max_drift_ppm: 500,
            kp_permille: 700,
            ki_permille: 120,
            ema_alpha_permille: 250,
            deadband_ppm: 2,
            max_integral_ppm: 1_500,
        }
    }

    pub fn validate(&self) -> Result<(), AlsaUsbSyncError> {
        if self.nominal_rate_hz < MIN_SUPPORTED_RATE_HZ
            || self.nominal_rate_hz > MAX_SUPPORTED_RATE_HZ
        {
            return Err(AlsaUsbSyncError::InvalidSampleRate {
                sample_rate_hz: self.nominal_rate_hz,
            });
        }
        if self.max_drift_ppm <= 0 || self.max_drift_ppm > MAX_ALLOWED_DRIFT_PPM {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("最大漂移上限必须在 1..=2000 ppm 之间"),
            });
        }
        if self.ema_alpha_permille == 0 || self.ema_alpha_permille > 1_000 {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("EMA 平滑系数千分比必须在 1..=1000 之间"),
            });
        }
        if self.kp_permille < 0 || self.ki_permille < 0 {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("PI 控制增益不能为负数"),
            });
        }
        if self.deadband_ppm < 0 || self.deadband_ppm >= self.max_drift_ppm {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("死区阈值必须非负且小于最大漂移上限"),
            });
        }
        if self.max_integral_ppm <= 0 {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("积分限幅必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftTelemetry {
    pub measured_rate_hz_milli: u64,
    pub instant_ppm: i32,
    pub smoothed_ppm: i32,
    pub compensated_ppm: i32,
    pub ratio_q16_16: u64,
    pub integral_ppm: i64,
    pub sample_count: u64,
    pub clamped: bool,
}

#[derive(Debug, Clone)]
pub struct ImplicitFeedbackDriftCompensator {
    config: ClockDriftConfig,
    nominal_q16_16: u64,
    min_frames_per_packet: u32,
    max_frames_per_packet: u32,
    last_timestamp_ns: Option<u64>,
    fractional_accum_q16: u64,
    telemetry: DriftTelemetry,
}

impl ImplicitFeedbackDriftCompensator {
    pub fn new(
        pair: &ImplicitFeedbackPair,
        config: ClockDriftConfig,
    ) -> Result<Self, AlsaUsbSyncError> {
        config.validate()?;
        if pair.sample_rate_hz != config.nominal_rate_hz {
            return Err(AlsaUsbSyncError::InvalidDriftConfig {
                detail: String::from("配对采样率与漂移补偿器标称采样率不一致"),
            });
        }
        let telemetry = DriftTelemetry {
            measured_rate_hz_milli: u64::from(config.nominal_rate_hz) * 1_000,
            instant_ppm: 0,
            smoothed_ppm: 0,
            compensated_ppm: 0,
            ratio_q16_16: Q16_SCALE,
            integral_ppm: 0,
            sample_count: 0,
            clamped: false,
        };
        Ok(Self {
            config,
            nominal_q16_16: pair.nominal_q16_16,
            min_frames_per_packet: pair.min_frames_per_packet,
            max_frames_per_packet: pair.max_frames_per_packet,
            last_timestamp_ns: None,
            fractional_accum_q16: 0,
            telemetry,
        })
    }

    pub fn ingest_sample(
        &mut self,
        sample: FeedbackPacketSample,
    ) -> Result<DriftTelemetry, AlsaUsbSyncError> {
        if sample.packet_count == 0 {
            return Err(AlsaUsbSyncError::InvalidFeedbackSample {
                detail: String::from("数据包计数不能为 0"),
            });
        }
        if sample.observed_frames == 0 {
            return Err(AlsaUsbSyncError::InvalidFeedbackSample {
                detail: String::from("观测帧数不能为 0"),
            });
        }

        let Some(prev_ns) = self.last_timestamp_ns else {
            self.last_timestamp_ns = Some(sample.timestamp_ns);
            return Ok(self.telemetry.clone());
        };

        if sample.timestamp_ns <= prev_ns {
            return Err(AlsaUsbSyncError::NonMonotonicTimestamp {
                previous_ns: prev_ns,
                current_ns: sample.timestamp_ns,
            });
        }

        let delta_ns = sample.timestamp_ns - prev_ns;
        self.last_timestamp_ns = Some(sample.timestamp_ns);

        let frames_u128 = u128::from(sample.observed_frames);
        let measured_milli_u128 =
            frames_u128.saturating_mul(1_000_000_000_000_u128) / u128::from(delta_ns);
        let measured_milli = measured_milli_u128.min(u128::from(u64::MAX)) as u64;
        let nominal_milli = i128::from(self.config.nominal_rate_hz) * 1_000_i128;
        let diff_milli = i128::from(measured_milli) - nominal_milli;
        let instant_ppm_i128 = (diff_milli * 1_000_000_i128) / nominal_milli;

        let max_ppm = i128::from(self.config.max_drift_ppm);
        let clamped = instant_ppm_i128.abs() > max_ppm;
        let instant_ppm = instant_ppm_i128.clamp(-max_ppm, max_ppm) as i32;

        let alpha = i64::from(self.config.ema_alpha_permille);
        let smoothed_ppm = if self.telemetry.sample_count == 0 {
            instant_ppm
        } else {
            let num = alpha * i64::from(instant_ppm)
                + (1_000_i64 - alpha) * i64::from(self.telemetry.smoothed_ppm);
            (num / 1_000_i64) as i32
        };

        let error_ppm = if smoothed_ppm.abs() <= self.config.deadband_ppm {
            0_i64
        } else {
            i64::from(smoothed_ppm)
        };

        let next_integral = (self.telemetry.integral_ppm + error_ppm)
            .clamp(-self.config.max_integral_ppm, self.config.max_integral_ppm);
        let p_term = (error_ppm * i64::from(self.config.kp_permille)) / 1_000_i64;
        let i_term = (next_integral * i64::from(self.config.ki_permille)) / 1_000_i64;
        let raw_comp = p_term + i_term;
        let comp_clamped = raw_comp.clamp(
            -i64::from(self.config.max_drift_ppm),
            i64::from(self.config.max_drift_ppm),
        ) as i32;

        let ratio_numer = (1_000_000_i128 + i128::from(comp_clamped)) * i128::from(Q16_SCALE);
        let ratio_q16_16 = (ratio_numer / 1_000_000_i128).max(1) as u64;

        self.telemetry = DriftTelemetry {
            measured_rate_hz_milli: measured_milli,
            instant_ppm,
            smoothed_ppm,
            compensated_ppm: comp_clamped,
            ratio_q16_16,
            integral_ppm: next_integral,
            sample_count: self.telemetry.sample_count.saturating_add(1),
            clamped,
        };

        Ok(self.telemetry.clone())
    }

    pub fn next_packet_frames(&mut self) -> Result<u32, AlsaUsbSyncError> {
        let adjusted_q16 = (u128::from(self.nominal_q16_16)
            .saturating_mul(u128::from(self.telemetry.ratio_q16_16))
            / u128::from(Q16_SCALE)) as u64;
        let total_q16 = adjusted_q16.saturating_add(self.fractional_accum_q16);
        let whole_frames = (total_q16 / Q16_SCALE) as u32;
        self.fractional_accum_q16 = total_q16 % Q16_SCALE;
        let bounded = whole_frames.clamp(self.min_frames_per_packet, self.max_frames_per_packet);
        if bounded == 0 {
            return Err(AlsaUsbSyncError::InvalidFeedbackSample {
                detail: String::from("计算出的目标等时包帧数为 0"),
            });
        }
        Ok(bounded)
    }

    pub fn current_telemetry(&self) -> &DriftTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        self.last_timestamp_ns = None;
        self.fractional_accum_q16 = 0;
        self.telemetry = DriftTelemetry {
            measured_rate_hz_milli: u64::from(self.config.nominal_rate_hz) * 1_000,
            instant_ppm: 0,
            smoothed_ppm: 0,
            compensated_ppm: 0,
            ratio_q16_16: Q16_SCALE,
            integral_ppm: 0,
            sample_count: 0,
            clamped: false,
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodAlignmentSpec {
    pub sample_rate_hz: u32,
    pub period_frames: u32,
    pub periods_per_buffer: u32,
    pub service_interval_us: u32,
    pub alignment_quantum_frames: u32,
    pub start_threshold_periods: u32,
    pub stop_threshold_periods: u32,
}

impl PeriodAlignmentSpec {
    pub fn validate(&self) -> Result<(), AlsaUsbSyncError> {
        if self.sample_rate_hz < MIN_SUPPORTED_RATE_HZ
            || self.sample_rate_hz > MAX_SUPPORTED_RATE_HZ
        {
            return Err(AlsaUsbSyncError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.period_frames == 0 {
            return Err(AlsaUsbSyncError::InvalidPeriodFrames {
                period_frames: self.period_frames,
            });
        }
        if self.periods_per_buffer < 2 || self.periods_per_buffer > 16 {
            return Err(AlsaUsbSyncError::InvalidPeriodCount {
                periods_per_buffer: self.periods_per_buffer,
            });
        }
        if self.service_interval_us == 0 {
            return Err(AlsaUsbSyncError::InvalidMicroframeInterval { b_interval: 0 });
        }
        if self.alignment_quantum_frames == 0 {
            return Err(AlsaUsbSyncError::InvalidAlignmentQuantum {
                quantum_frames: self.alignment_quantum_frames,
            });
        }
        if self.start_threshold_periods == 0
            || self.start_threshold_periods > self.periods_per_buffer
            || self.stop_threshold_periods == 0
            || self.stop_threshold_periods > self.periods_per_buffer
        {
            return Err(AlsaUsbSyncError::InvalidThresholdConfig {
                start_periods: self.start_threshold_periods,
                stop_periods: self.stop_threshold_periods,
                buffer_periods: self.periods_per_buffer,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodAlignmentPlan {
    pub aligned_period_frames: u32,
    pub buffer_frames: u32,
    pub period_duration_us: u64,
    pub buffer_duration_us: u64,
    pub packets_per_period: u32,
    pub packets_per_buffer: u32,
    pub remainder_frames_per_period: u32,
    pub start_threshold_frames: u32,
    pub stop_threshold_frames: u32,
    pub recommended_urb_queue_depth: u32,
}

pub fn compute_period_alignment(
    spec: &PeriodAlignmentSpec,
) -> Result<PeriodAlignmentPlan, AlsaUsbSyncError> {
    spec.validate()?;

    let q = spec.alignment_quantum_frames;
    let aligned_period_frames = spec.period_frames.div_ceil(q).saturating_mul(q);
    let buffer_frames = aligned_period_frames.saturating_mul(spec.periods_per_buffer);

    let period_duration_us =
        (u64::from(aligned_period_frames) * 1_000_000_u64) / u64::from(spec.sample_rate_hz);
    let buffer_duration_us = period_duration_us.saturating_mul(u64::from(spec.periods_per_buffer));

    let interval_us = u64::from(spec.service_interval_us);
    let packets_per_period = period_duration_us.div_ceil(interval_us).max(1) as u32;
    let packets_per_buffer = packets_per_period.saturating_mul(spec.periods_per_buffer);

    let nominal_frames_per_pkt =
        ((u64::from(spec.sample_rate_hz) * interval_us) / 1_000_000_u64).max(1) as u32;
    let remainder_frames_per_period = aligned_period_frames % nominal_frames_per_pkt;

    let start_threshold_frames = aligned_period_frames.saturating_mul(spec.start_threshold_periods);
    let stop_threshold_frames = aligned_period_frames.saturating_mul(spec.stop_threshold_periods);

    let recommended_urb_queue_depth =
        packets_per_period.clamp(MIN_URB_QUEUE_DEPTH, MAX_URB_QUEUE_DEPTH);

    Ok(PeriodAlignmentPlan {
        aligned_period_frames,
        buffer_frames,
        period_duration_us,
        buffer_duration_us,
        packets_per_period,
        packets_per_buffer,
        remainder_frames_per_period,
        start_threshold_frames,
        stop_threshold_frames,
        recommended_urb_queue_depth,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodStepResult {
    pub completed_periods: u32,
    pub buffered_frames: u32,
    pub phase_offset_frames: u32,
    pub total_frames_processed: u64,
}

#[derive(Debug, Clone)]
pub struct PeriodBoundaryScheduler {
    aligned_period_frames: u32,
    buffer_frames: u32,
    buffered_frames: u32,
    phase_offset_frames: u32,
    total_frames_processed: u64,
}

impl PeriodBoundaryScheduler {
    pub fn new(plan: &PeriodAlignmentPlan) -> Result<Self, AlsaUsbSyncError> {
        if plan.aligned_period_frames == 0 {
            return Err(AlsaUsbSyncError::InvalidPeriodFrames {
                period_frames: plan.aligned_period_frames,
            });
        }
        if plan.buffer_frames < plan.aligned_period_frames {
            return Err(AlsaUsbSyncError::BufferAlignmentViolation {
                frames: plan.buffer_frames,
                quantum: plan.aligned_period_frames,
            });
        }
        Ok(Self {
            aligned_period_frames: plan.aligned_period_frames,
            buffer_frames: plan.buffer_frames,
            buffered_frames: 0,
            phase_offset_frames: 0,
            total_frames_processed: 0,
        })
    }

    pub fn advance_frames(&mut self, frames: u32) -> Result<PeriodStepResult, AlsaUsbSyncError> {
        let next_buffered = self.buffered_frames.saturating_add(frames);
        if next_buffered > self.buffer_frames {
            return Err(AlsaUsbSyncError::QueueCapacityExceeded {
                pending: next_buffered,
                capacity: self.buffer_frames,
            });
        }
        self.buffered_frames = next_buffered;
        let next_phase = self.phase_offset_frames.saturating_add(frames);
        let completed_periods = next_phase / self.aligned_period_frames;
        self.phase_offset_frames = next_phase % self.aligned_period_frames;
        self.total_frames_processed = self
            .total_frames_processed
            .saturating_add(u64::from(frames));

        Ok(PeriodStepResult {
            completed_periods,
            buffered_frames: self.buffered_frames,
            phase_offset_frames: self.phase_offset_frames,
            total_frames_processed: self.total_frames_processed,
        })
    }

    pub fn consume_period(&mut self) -> Result<(), AlsaUsbSyncError> {
        if self.buffered_frames < self.aligned_period_frames {
            return Err(AlsaUsbSyncError::InsufficientBufferedFrames {
                available: self.buffered_frames,
                required: self.aligned_period_frames,
            });
        }
        self.buffered_frames -= self.aligned_period_frames;
        Ok(())
    }

    pub fn realign_to_boundary(&mut self) -> u32 {
        let dropped = self.phase_offset_frames;
        self.phase_offset_frames = 0;
        dropped
    }

    pub fn buffered_frames(&self) -> u32 {
        self.buffered_frames
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: &'static str,
    pub severity: AuditSeverity,
    pub message: String,
}

pub fn audit_implicit_feedback_pipeline(
    pair: &ImplicitFeedbackPair,
    config: &ClockDriftConfig,
    spec: &PeriodAlignmentSpec,
) -> Result<Vec<AuditFinding>, AlsaUsbSyncError> {
    config.validate()?;
    let plan = compute_period_alignment(spec)?;
    let mut findings = Vec::new();

    if pair.sample_rate_hz != config.nominal_rate_hz || pair.sample_rate_hz != spec.sample_rate_hz {
        findings.push(AuditFinding {
            code: "RATE_MISMATCH",
            severity: AuditSeverity::Error,
            message: String::from("配对端点、漂移补偿器与周期规范的采样率不一致"),
        });
    }
    if plan.remainder_frames_per_period != 0 {
        findings.push(AuditFinding {
            code: "NON_INTEGRAL_PACKET_ALIGNMENT",
            severity: AuditSeverity::Warning,
            message: String::from("周期帧数不是每包标称帧数的整数倍，需启用小数累加调度"),
        });
    }
    if spec.periods_per_buffer < 3 {
        findings.push(AuditFinding {
            code: "LOW_BUFFER_HEADROOM",
            severity: AuditSeverity::Warning,
            message: String::from("缓冲周期数小于 3，高负载抖动下可能增加 XRUN 风险"),
        });
    }
    if pair.pairing_source == PairingSource::ExplicitSynchAddress {
        findings.push(AuditFinding {
            code: "EXPLICIT_SYNCH_ADDR",
            severity: AuditSeverity::Info,
            message: String::from("已使用描述符显式 bSynchAddress 关联隐式反馈端点"),
        });
    } else {
        findings.push(AuditFinding {
            code: "CAPTURE_IMPLICIT_PAIR",
            severity: AuditSeverity::Info,
            message: String::from("已通过同接口采集 IN 端点完成隐式反馈配对"),
        });
    }

    Ok(findings)
}

#[cfg(test)]
mod tests;
