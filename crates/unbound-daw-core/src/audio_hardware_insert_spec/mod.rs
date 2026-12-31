use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 8_192;
const MIN_TRIM_DB: f64 = -48.0;
const MAX_TRIM_DB: f64 = 24.0;
const DEFAULT_DRIFT_WARNING_FRAMES: u32 = 64;
const MIN_RELIABLE_CONFIDENCE: f64 = 0.6;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct InsertSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelIndex(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertChannelLayout {
    Mono,
    Stereo,
    DualMono,
    MidSide,
}

impl InsertChannelLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::DualMono | Self::MidSide => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::DualMono => "双单声道",
            Self::MidSide => "中侧声道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertPhasePolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CalibrationStatus {
    Uncalibrated,
    Measured,
    ManualOverride,
    DriftWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompensationMode {
    Automatic,
    Manual,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertBypassMode {
    Active,
    SoftBypass,
    HardBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InsertState {
    Active,
    Bypassed,
    Faulted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePortPair {
    pub send_channels: Vec<ChannelIndex>,
    pub return_channels: Vec<ChannelIndex>,
    pub layout: InsertChannelLayout,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationRecord {
    pub status: CalibrationStatus,
    pub measured_rtl_frames: u32,
    pub driver_reported_rtl_frames: u32,
    pub residual_offset_frames: i64,
    pub measured_sample_rate_hz: u32,
    pub confidence_score: f64,
    pub phase_inverted_detected: bool,
}

impl CalibrationRecord {
    pub fn uncalibrated(driver_reported_rtl_frames: u32, sample_rate_hz: u32) -> Self {
        Self {
            status: CalibrationStatus::Uncalibrated,
            measured_rtl_frames: driver_reported_rtl_frames,
            driver_reported_rtl_frames,
            residual_offset_frames: 0,
            measured_sample_rate_hz: sample_rate_hz,
            confidence_score: 0.0,
            phase_inverted_detected: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareInsertConfig {
    pub id: InsertSlotId,
    pub name: String,
    pub host_bus: BusId,
    pub order_index: u16,
    pub ports: HardwarePortPair,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub adc_latency_frames: u32,
    pub dac_latency_frames: u32,
    pub safety_margin_frames: u32,
    pub manual_offset_frames: i64,
    pub send_trim_db: f64,
    pub return_trim_db: f64,
    pub wet_mix: f64,
    pub phase: InsertPhasePolarity,
    pub compensation_mode: CompensationMode,
    pub bypass_mode: InsertBypassMode,
    pub calibration: CalibrationRecord,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PingMeasurementInput {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub driver_reported_rtl_frames: u32,
    pub impulse_sent_frame: u64,
    pub peak_detected_frame: u64,
    pub peak_amplitude: f64,
    pub noise_floor_rms: f64,
    pub peak_signed_negative: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotLatencyBreakdown {
    pub slot_id: InsertSlotId,
    pub host_bus: BusId,
    pub order_index: u16,
    pub active_rtl_frames: u32,
    pub driver_rtl_frames: u32,
    pub measured_residual_frames: i64,
    pub safety_margin_frames: u32,
    pub manual_offset_frames: i64,
    pub compensation_delay_frames: u32,
    pub contributed_path_latency_frames: u32,
    pub effective_latency_ms: f64,
    pub effective_state: InsertState,
    pub requires_recalibration: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusAlignmentPlan {
    pub bus_id: BusId,
    pub total_insert_latency_frames: u32,
    pub slot_breakdowns: Vec<SlotLatencyBreakdown>,
    pub alignment_delay_frames: u32,
    pub total_aligned_latency_frames: u32,
    pub total_aligned_latency_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionInsertRoutingPlan {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub max_allowed_rtl_frames: u32,
    pub bus_plans: BTreeMap<BusId, BusAlignmentPlan>,
    pub max_session_latency_frames: u32,
    pub max_session_latency_ms: f64,
    pub active_slot_count: usize,
    pub bypassed_slot_count: usize,
    pub used_send_ports: BTreeSet<ChannelIndex>,
    pub used_return_ports: BTreeSet<ChannelIndex>,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HardwareInsertError {
    EmptyInsertName {
        slot_id: InsertSlotId,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBufferFrames {
        buffer_frames: u32,
    },
    ChannelLayoutMismatch {
        slot_id: InsertSlotId,
        expected: usize,
        send_count: usize,
        return_count: usize,
    },
    DuplicatePortInSlot {
        slot_id: InsertSlotId,
        port: ChannelIndex,
    },
    PortConflictAcrossSlots {
        port: ChannelIndex,
        first_slot: InsertSlotId,
        second_slot: InsertSlotId,
    },
    InvalidWetMix {
        slot_id: InsertSlotId,
        wet_mix: f64,
    },
    InvalidTrimDb {
        slot_id: InsertSlotId,
        trim_db: f64,
    },
    InvalidConfidenceScore {
        slot_id: InsertSlotId,
        confidence_score: f64,
    },
    SampleRateMismatchCalibration {
        slot_id: InsertSlotId,
        config_hz: u32,
        calibrated_hz: u32,
    },
    LatencyExceedsCeiling {
        slot_id: InsertSlotId,
        total_frames: u32,
        max_frames: u32,
    },
    NegativeEffectiveLatency {
        slot_id: InsertSlotId,
        computed_frames: i64,
    },
    DuplicateSlotId {
        slot_id: InsertSlotId,
    },
    DuplicateOrderIndex {
        bus_id: BusId,
        order_index: u16,
    },
    SlotNotFound {
        slot_id: InsertSlotId,
    },
    InvalidPingFrames {
        impulse_sent_frame: u64,
        peak_detected_frame: u64,
    },
    InvalidPingAmplitude {
        peak_amplitude: f64,
        noise_floor_rms: f64,
    },
    PingLatencyOverflow {
        measured_frames: u64,
    },
    SampleRateMismatchSlot {
        slot_id: InsertSlotId,
        session_hz: u32,
        slot_hz: u32,
    },
    BufferFramesMismatchSlot {
        slot_id: InsertSlotId,
        session_frames: u32,
        slot_frames: u32,
    },
    FeedbackLoopRisk {
        port: ChannelIndex,
        send_slot: InsertSlotId,
        return_slot: InsertSlotId,
    },
    LatencyArithmeticOverflow {
        slot_id: InsertSlotId,
    },
}

impl fmt::Display for HardwareInsertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInsertName { slot_id } => {
                write!(f, "硬件插入槽位 {} 名称不能为空", slot_id.0)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {} Hz 无效，必须在 {} Hz 至 {} Hz 范围内",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidBufferFrames { buffer_frames } => {
                write!(
                    f,
                    "缓冲帧数 {} 无效，必须在 {} 至 {} 范围内",
                    buffer_frames, MIN_BUFFER_FRAMES, MAX_BUFFER_FRAMES
                )
            }
            Self::ChannelLayoutMismatch {
                slot_id,
                expected,
                send_count,
                return_count,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 声道布局不匹配，期望 {} 路，实际发送 {} 路、返回 {} 路",
                    slot_id.0, expected, send_count, return_count
                )
            }
            Self::DuplicatePortInSlot { slot_id, port } => {
                write!(
                    f,
                    "硬件插入槽位 {} 内部存在重复物理端口 {}",
                    slot_id.0, port.0
                )
            }
            Self::PortConflictAcrossSlots {
                port,
                first_slot,
                second_slot,
            } => {
                write!(
                    f,
                    "物理端口 {} 在槽位 {} 与槽位 {} 之间发生路由冲突",
                    port.0, first_slot.0, second_slot.0
                )
            }
            Self::InvalidWetMix { slot_id, wet_mix } => {
                write!(
                    f,
                    "硬件插入槽位 {} 湿声比例 {} 无效，必须为 0.0 至 1.0 之间的有限数值",
                    slot_id.0, wet_mix
                )
            }
            Self::InvalidTrimDb { slot_id, trim_db } => {
                write!(
                    f,
                    "硬件插入槽位 {} 增益微调 {} dB 无效，必须在 {} 至 {} dB 范围内",
                    slot_id.0, trim_db, MIN_TRIM_DB, MAX_TRIM_DB
                )
            }
            Self::InvalidConfidenceScore {
                slot_id,
                confidence_score,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 校准置信度 {} 无效，必须为 0.0 至 1.0 之间的有限数值",
                    slot_id.0, confidence_score
                )
            }
            Self::SampleRateMismatchCalibration {
                slot_id,
                config_hz,
                calibrated_hz,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 当前采样率 {} Hz 与校准采样率 {} Hz 不一致",
                    slot_id.0, config_hz, calibrated_hz
                )
            }
            Self::LatencyExceedsCeiling {
                slot_id,
                total_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 往返延迟 {} 帧超出上限 {} 帧",
                    slot_id.0, total_frames, max_frames
                )
            }
            Self::NegativeEffectiveLatency {
                slot_id,
                computed_frames,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 计算得到的有效延迟 {} 帧为负数",
                    slot_id.0, computed_frames
                )
            }
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "硬件插入槽位编号 {} 重复注册", slot_id.0)
            }
            Self::DuplicateOrderIndex {
                bus_id,
                order_index,
            } => {
                write!(
                    f,
                    "总线 {} 上的插入链顺序索引 {} 重复",
                    bus_id.0, order_index
                )
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到硬件插入槽位 {}", slot_id.0)
            }
            Self::InvalidPingFrames {
                impulse_sent_frame,
                peak_detected_frame,
            } => {
                write!(
                    f,
                    "脉冲探测帧位置无效，发送帧 {} 大于检测峰值帧 {}",
                    impulse_sent_frame, peak_detected_frame
                )
            }
            Self::InvalidPingAmplitude {
                peak_amplitude,
                noise_floor_rms,
            } => {
                write!(
                    f,
                    "脉冲探测幅度无效，峰值 {}、底噪均方根 {}",
                    peak_amplitude, noise_floor_rms
                )
            }
            Self::PingLatencyOverflow { measured_frames } => {
                write!(
                    f,
                    "脉冲探测往返延迟 {} 帧超出 32 位无符号范围",
                    measured_frames
                )
            }
            Self::SampleRateMismatchSlot {
                slot_id,
                session_hz,
                slot_hz,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 采样率 {} Hz 与会话采样率 {} Hz 不一致",
                    slot_id.0, slot_hz, session_hz
                )
            }
            Self::BufferFramesMismatchSlot {
                slot_id,
                session_frames,
                slot_frames,
            } => {
                write!(
                    f,
                    "硬件插入槽位 {} 缓冲帧数 {} 与会话缓冲帧数 {} 不一致",
                    slot_id.0, slot_frames, session_frames
                )
            }
            Self::FeedbackLoopRisk {
                port,
                send_slot,
                return_slot,
            } => {
                write!(
                    f,
                    "物理端口 {} 同时作为槽位 {} 的发送端与槽位 {} 的返回端，存在反馈啸叫风险",
                    port.0, send_slot.0, return_slot.0
                )
            }
            Self::LatencyArithmeticOverflow { slot_id } => {
                write!(f, "硬件插入槽位 {} 延迟累加发生整数溢出", slot_id.0)
            }
        }
    }
}

impl Error for HardwareInsertError {}

pub fn frames_to_ms(frames: u32, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (frames as f64) * 1_000.0 / (sample_rate_hz as f64)
}

pub fn ms_to_frames_round(ms: f64, sample_rate_hz: u32) -> u32 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let frames = (ms * (sample_rate_hz as f64) / 1_000.0).round();
    if frames >= u32::MAX as f64 {
        u32::MAX
    } else {
        frames as u32
    }
}

pub fn parallel_blend_gains(wet_mix: f64) -> (f64, f64) {
    let clamped = if wet_mix.is_finite() {
        wet_mix.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let angle = clamped * std::f64::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), HardwareInsertError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(HardwareInsertError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_buffer_frames(buffer_frames: u32) -> Result<(), HardwareInsertError> {
    if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&buffer_frames) {
        return Err(HardwareInsertError::InvalidBufferFrames { buffer_frames });
    }
    Ok(())
}

pub fn estimate_rtl_from_ping(
    input: &PingMeasurementInput,
) -> Result<CalibrationRecord, HardwareInsertError> {
    validate_sample_rate(input.sample_rate_hz)?;
    validate_buffer_frames(input.buffer_frames)?;
    if input.peak_detected_frame < input.impulse_sent_frame {
        return Err(HardwareInsertError::InvalidPingFrames {
            impulse_sent_frame: input.impulse_sent_frame,
            peak_detected_frame: input.peak_detected_frame,
        });
    }
    if !input.peak_amplitude.is_finite()
        || !input.noise_floor_rms.is_finite()
        || input.peak_amplitude <= 0.0
        || input.noise_floor_rms < 0.0
    {
        return Err(HardwareInsertError::InvalidPingAmplitude {
            peak_amplitude: input.peak_amplitude,
            noise_floor_rms: input.noise_floor_rms,
        });
    }

    let delta = input.peak_detected_frame - input.impulse_sent_frame;
    let measured_rtl_frames =
        u32::try_from(delta).map_err(|_| HardwareInsertError::PingLatencyOverflow {
            measured_frames: delta,
        })?;

    let residual_offset_frames =
        (measured_rtl_frames as i64) - (input.driver_reported_rtl_frames as i64);

    let confidence_score = if input.noise_floor_rms == 0.0 {
        1.0
    } else {
        let snr = input.peak_amplitude / input.noise_floor_rms;
        let snr_db = 20.0 * snr.log10();
        ((snr_db - 12.0) / 48.0).clamp(0.0, 1.0)
    };

    let status = if confidence_score < MIN_RELIABLE_CONFIDENCE
        || residual_offset_frames.unsigned_abs() > DEFAULT_DRIFT_WARNING_FRAMES as u64
    {
        CalibrationStatus::DriftWarning
    } else {
        CalibrationStatus::Measured
    };

    Ok(CalibrationRecord {
        status,
        measured_rtl_frames,
        driver_reported_rtl_frames: input.driver_reported_rtl_frames,
        residual_offset_frames,
        measured_sample_rate_hz: input.sample_rate_hz,
        confidence_score,
        phase_inverted_detected: input.peak_signed_negative,
    })
}

pub fn validate_insert_config(config: &HardwareInsertConfig) -> Result<(), HardwareInsertError> {
    if config.name.trim().is_empty() {
        return Err(HardwareInsertError::EmptyInsertName { slot_id: config.id });
    }
    validate_sample_rate(config.sample_rate_hz)?;
    validate_buffer_frames(config.buffer_frames)?;

    let expected = config.ports.layout.channel_count();
    let send_count = config.ports.send_channels.len();
    let return_count = config.ports.return_channels.len();
    if send_count != expected || return_count != expected {
        return Err(HardwareInsertError::ChannelLayoutMismatch {
            slot_id: config.id,
            expected,
            send_count,
            return_count,
        });
    }

    let mut seen_send = BTreeSet::new();
    for port in &config.ports.send_channels {
        if !seen_send.insert(*port) {
            return Err(HardwareInsertError::DuplicatePortInSlot {
                slot_id: config.id,
                port: *port,
            });
        }
    }

    let mut seen_return = BTreeSet::new();
    for port in &config.ports.return_channels {
        if !seen_return.insert(*port) {
            return Err(HardwareInsertError::DuplicatePortInSlot {
                slot_id: config.id,
                port: *port,
            });
        }
    }

    if !config.wet_mix.is_finite() || !(0.0..=1.0).contains(&config.wet_mix) {
        return Err(HardwareInsertError::InvalidWetMix {
            slot_id: config.id,
            wet_mix: config.wet_mix,
        });
    }

    if !config.send_trim_db.is_finite()
        || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&config.send_trim_db)
    {
        return Err(HardwareInsertError::InvalidTrimDb {
            slot_id: config.id,
            trim_db: config.send_trim_db,
        });
    }

    if !config.return_trim_db.is_finite()
        || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&config.return_trim_db)
    {
        return Err(HardwareInsertError::InvalidTrimDb {
            slot_id: config.id,
            trim_db: config.return_trim_db,
        });
    }

    if !config.calibration.confidence_score.is_finite()
        || !(0.0..=1.0).contains(&config.calibration.confidence_score)
    {
        return Err(HardwareInsertError::InvalidConfidenceScore {
            slot_id: config.id,
            confidence_score: config.calibration.confidence_score,
        });
    }

    if config.calibration.status != CalibrationStatus::Uncalibrated
        && config.calibration.measured_sample_rate_hz != config.sample_rate_hz
    {
        return Err(HardwareInsertError::SampleRateMismatchCalibration {
            slot_id: config.id,
            config_hz: config.sample_rate_hz,
            calibrated_hz: config.calibration.measured_sample_rate_hz,
        });
    }

    Ok(())
}

pub fn compute_slot_latency_breakdown(
    config: &HardwareInsertConfig,
    max_allowed_rtl_frames: u32,
) -> Result<SlotLatencyBreakdown, HardwareInsertError> {
    validate_insert_config(config)?;

    let driver_rtl_frames = config
        .adc_latency_frames
        .checked_add(config.dac_latency_frames)
        .and_then(|v| v.checked_add(config.buffer_frames.saturating_mul(2)))
        .ok_or(HardwareInsertError::LatencyArithmeticOverflow { slot_id: config.id })?;

    let measured_residual_frames = match config.calibration.status {
        CalibrationStatus::Uncalibrated => 0,
        CalibrationStatus::Measured
        | CalibrationStatus::ManualOverride
        | CalibrationStatus::DriftWarning => config.calibration.residual_offset_frames,
    };

    let requires_recalibration = matches!(
        config.calibration.status,
        CalibrationStatus::Uncalibrated | CalibrationStatus::DriftWarning
    );

    let effective_state = match config.bypass_mode {
        InsertBypassMode::Active => InsertState::Active,
        InsertBypassMode::SoftBypass | InsertBypassMode::HardBypass => InsertState::Bypassed,
    };

    if config.bypass_mode == InsertBypassMode::HardBypass {
        return Ok(SlotLatencyBreakdown {
            slot_id: config.id,
            host_bus: config.host_bus,
            order_index: config.order_index,
            active_rtl_frames: 0,
            driver_rtl_frames,
            measured_residual_frames,
            safety_margin_frames: config.safety_margin_frames,
            manual_offset_frames: config.manual_offset_frames,
            compensation_delay_frames: 0,
            contributed_path_latency_frames: 0,
            effective_latency_ms: 0.0,
            effective_state,
            requires_recalibration,
        });
    }

    let base_rtl_i64 = match config.compensation_mode {
        CompensationMode::Automatic => {
            (driver_rtl_frames as i64)
                + measured_residual_frames
                + (config.safety_margin_frames as i64)
        }
        CompensationMode::Manual => {
            (driver_rtl_frames as i64)
                + config.manual_offset_frames
                + (config.safety_margin_frames as i64)
        }
        CompensationMode::Disabled => driver_rtl_frames as i64,
    };

    if base_rtl_i64 < 0 {
        return Err(HardwareInsertError::NegativeEffectiveLatency {
            slot_id: config.id,
            computed_frames: base_rtl_i64,
        });
    }

    let active_rtl_frames = u32::try_from(base_rtl_i64)
        .map_err(|_| HardwareInsertError::LatencyArithmeticOverflow { slot_id: config.id })?;

    if active_rtl_frames > max_allowed_rtl_frames {
        return Err(HardwareInsertError::LatencyExceedsCeiling {
            slot_id: config.id,
            total_frames: active_rtl_frames,
            max_frames: max_allowed_rtl_frames,
        });
    }

    let compensation_delay_frames = if config.compensation_mode == CompensationMode::Disabled {
        0
    } else {
        active_rtl_frames
    };

    let contributed_path_latency_frames = active_rtl_frames;
    let effective_latency_ms = frames_to_ms(active_rtl_frames, config.sample_rate_hz);

    Ok(SlotLatencyBreakdown {
        slot_id: config.id,
        host_bus: config.host_bus,
        order_index: config.order_index,
        active_rtl_frames,
        driver_rtl_frames,
        measured_residual_frames,
        safety_margin_frames: config.safety_margin_frames,
        manual_offset_frames: config.manual_offset_frames,
        compensation_delay_frames,
        contributed_path_latency_frames,
        effective_latency_ms,
        effective_state,
        requires_recalibration,
    })
}

pub fn verify_phase_coherent_alignment(plan: &SessionInsertRoutingPlan) -> bool {
    plan.bus_plans
        .values()
        .all(|bus| bus.total_aligned_latency_frames == plan.max_session_latency_frames)
}

#[derive(Debug, Clone, Default)]
pub struct InsertRoutingRegistry {
    slots: BTreeMap<InsertSlotId, HardwareInsertConfig>,
}

impl InsertRoutingRegistry {
    pub fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn get_slot(&self, slot_id: InsertSlotId) -> Option<&HardwareInsertConfig> {
        self.slots.get(&slot_id)
    }

    pub fn insert_slot(&mut self, config: HardwareInsertConfig) -> Result<(), HardwareInsertError> {
        validate_insert_config(&config)?;
        if self.slots.contains_key(&config.id) {
            return Err(HardwareInsertError::DuplicateSlotId { slot_id: config.id });
        }

        for existing in self.slots.values() {
            if existing.host_bus == config.host_bus && existing.order_index == config.order_index {
                return Err(HardwareInsertError::DuplicateOrderIndex {
                    bus_id: config.host_bus,
                    order_index: config.order_index,
                });
            }
        }

        self.slots.insert(config.id, config);
        Ok(())
    }

    pub fn remove_slot(
        &mut self,
        slot_id: InsertSlotId,
    ) -> Result<HardwareInsertConfig, HardwareInsertError> {
        self.slots
            .remove(&slot_id)
            .ok_or(HardwareInsertError::SlotNotFound { slot_id })
    }

    pub fn set_bypass_mode(
        &mut self,
        slot_id: InsertSlotId,
        bypass_mode: InsertBypassMode,
    ) -> Result<(), HardwareInsertError> {
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(HardwareInsertError::SlotNotFound { slot_id })?;
        slot.bypass_mode = bypass_mode;
        Ok(())
    }

    pub fn apply_calibration(
        &mut self,
        slot_id: InsertSlotId,
        record: CalibrationRecord,
    ) -> Result<(), HardwareInsertError> {
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(HardwareInsertError::SlotNotFound { slot_id })?;
        if record.status != CalibrationStatus::Uncalibrated
            && record.measured_sample_rate_hz != slot.sample_rate_hz
        {
            return Err(HardwareInsertError::SampleRateMismatchCalibration {
                slot_id,
                config_hz: slot.sample_rate_hz,
                calibrated_hz: record.measured_sample_rate_hz,
            });
        }
        if !record.confidence_score.is_finite() || !(0.0..=1.0).contains(&record.confidence_score) {
            return Err(HardwareInsertError::InvalidConfidenceScore {
                slot_id,
                confidence_score: record.confidence_score,
            });
        }
        slot.calibration = record;
        Ok(())
    }

    pub fn set_manual_offset(
        &mut self,
        slot_id: InsertSlotId,
        manual_offset_frames: i64,
    ) -> Result<(), HardwareInsertError> {
        let slot = self
            .slots
            .get_mut(&slot_id)
            .ok_or(HardwareInsertError::SlotNotFound { slot_id })?;
        slot.manual_offset_frames = manual_offset_frames;
        slot.compensation_mode = CompensationMode::Manual;
        slot.calibration.status = CalibrationStatus::ManualOverride;
        Ok(())
    }

    pub fn build_routing_plan(
        &self,
        sample_rate_hz: u32,
        buffer_frames: u32,
        session_buses: &[BusId],
        max_allowed_rtl_frames: u32,
    ) -> Result<SessionInsertRoutingPlan, HardwareInsertError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_buffer_frames(buffer_frames)?;

        let mut send_owner: BTreeMap<ChannelIndex, InsertSlotId> = BTreeMap::new();
        let mut return_owner: BTreeMap<ChannelIndex, InsertSlotId> = BTreeMap::new();

        for config in self.slots.values() {
            if config.sample_rate_hz != sample_rate_hz {
                return Err(HardwareInsertError::SampleRateMismatchSlot {
                    slot_id: config.id,
                    session_hz: sample_rate_hz,
                    slot_hz: config.sample_rate_hz,
                });
            }
            if config.buffer_frames != buffer_frames {
                return Err(HardwareInsertError::BufferFramesMismatchSlot {
                    slot_id: config.id,
                    session_frames: buffer_frames,
                    slot_frames: config.buffer_frames,
                });
            }

            if config.bypass_mode == InsertBypassMode::HardBypass {
                continue;
            }

            for port in &config.ports.send_channels {
                if let Some(first_slot) = send_owner.insert(*port, config.id) {
                    return Err(HardwareInsertError::PortConflictAcrossSlots {
                        port: *port,
                        first_slot,
                        second_slot: config.id,
                    });
                }
            }

            for port in &config.ports.return_channels {
                if let Some(first_slot) = return_owner.insert(*port, config.id) {
                    return Err(HardwareInsertError::PortConflictAcrossSlots {
                        port: *port,
                        first_slot,
                        second_slot: config.id,
                    });
                }
            }
        }

        for (port, send_slot) in &send_owner {
            if let Some(return_slot) = return_owner.get(port) {
                if send_slot != return_slot {
                    return Err(HardwareInsertError::FeedbackLoopRisk {
                        port: *port,
                        send_slot: *send_slot,
                        return_slot: *return_slot,
                    });
                }
            }
        }

        let mut per_bus_slots: BTreeMap<BusId, Vec<SlotLatencyBreakdown>> = BTreeMap::new();
        for bus_id in session_buses {
            per_bus_slots.entry(*bus_id).or_default();
        }

        let mut active_slot_count: usize = 0;
        let mut bypassed_slot_count: usize = 0;

        for config in self.slots.values() {
            let breakdown = compute_slot_latency_breakdown(config, max_allowed_rtl_frames)?;
            match breakdown.effective_state {
                InsertState::Active => active_slot_count += 1,
                InsertState::Bypassed => bypassed_slot_count += 1,
                InsertState::Faulted => {}
            }
            per_bus_slots
                .entry(config.host_bus)
                .or_default()
                .push(breakdown);
        }

        let mut max_session_latency_frames: u32 = 0;
        let mut bus_plans: BTreeMap<BusId, BusAlignmentPlan> = BTreeMap::new();

        for (bus_id, mut breakdowns) in per_bus_slots {
            breakdowns.sort_by_key(|item| (item.order_index, item.slot_id));
            let mut total_insert_latency_frames: u32 = 0;
            for item in &breakdowns {
                total_insert_latency_frames = total_insert_latency_frames
                    .checked_add(item.contributed_path_latency_frames)
                    .ok_or(HardwareInsertError::LatencyArithmeticOverflow {
                        slot_id: item.slot_id,
                    })?;
            }
            if total_insert_latency_frames > max_session_latency_frames {
                max_session_latency_frames = total_insert_latency_frames;
            }
            bus_plans.insert(
                bus_id,
                BusAlignmentPlan {
                    bus_id,
                    total_insert_latency_frames,
                    slot_breakdowns: breakdowns,
                    alignment_delay_frames: 0,
                    total_aligned_latency_frames: total_insert_latency_frames,
                    total_aligned_latency_ms: frames_to_ms(
                        total_insert_latency_frames,
                        sample_rate_hz,
                    ),
                },
            );
        }

        for plan in bus_plans.values_mut() {
            let alignment = max_session_latency_frames - plan.total_insert_latency_frames;
            plan.alignment_delay_frames = alignment;
            plan.total_aligned_latency_frames = max_session_latency_frames;
            plan.total_aligned_latency_ms =
                frames_to_ms(max_session_latency_frames, sample_rate_hz);
        }

        let used_send_ports: BTreeSet<ChannelIndex> = send_owner.keys().copied().collect();
        let used_return_ports: BTreeSet<ChannelIndex> = return_owner.keys().copied().collect();
        let max_session_latency_ms = frames_to_ms(max_session_latency_frames, sample_rate_hz);

        let digest = compute_plan_digest(
            sample_rate_hz,
            buffer_frames,
            max_session_latency_frames,
            &bus_plans,
            &used_send_ports,
            &used_return_ports,
        );

        Ok(SessionInsertRoutingPlan {
            sample_rate_hz,
            buffer_frames,
            max_allowed_rtl_frames,
            bus_plans,
            max_session_latency_frames,
            max_session_latency_ms,
            active_slot_count,
            bypassed_slot_count,
            used_send_ports,
            used_return_ports,
            digest,
        })
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_plan_digest(
    sample_rate_hz: u32,
    buffer_frames: u32,
    max_session_latency_frames: u32,
    bus_plans: &BTreeMap<BusId, BusAlignmentPlan>,
    used_send_ports: &BTreeSet<ChannelIndex>,
    used_return_ports: &BTreeSet<ChannelIndex>,
) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    fnv1a_update(&mut hash, &sample_rate_hz.to_le_bytes());
    fnv1a_update(&mut hash, &buffer_frames.to_le_bytes());
    fnv1a_update(&mut hash, &max_session_latency_frames.to_le_bytes());
    for (bus_id, bus) in bus_plans {
        fnv1a_update(&mut hash, &bus_id.0.to_le_bytes());
        fnv1a_update(&mut hash, &bus.total_insert_latency_frames.to_le_bytes());
        fnv1a_update(&mut hash, &bus.alignment_delay_frames.to_le_bytes());
        for slot in &bus.slot_breakdowns {
            fnv1a_update(&mut hash, &slot.slot_id.0.to_le_bytes());
            fnv1a_update(&mut hash, &slot.order_index.to_le_bytes());
            fnv1a_update(&mut hash, &slot.active_rtl_frames.to_le_bytes());
            fnv1a_update(&mut hash, &slot.compensation_delay_frames.to_le_bytes());
        }
    }
    for port in used_send_ports {
        fnv1a_update(&mut hash, &port.0.to_le_bytes());
    }
    for port in used_return_ports {
        fnv1a_update(&mut hash, &port.0.to_le_bytes());
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests;
