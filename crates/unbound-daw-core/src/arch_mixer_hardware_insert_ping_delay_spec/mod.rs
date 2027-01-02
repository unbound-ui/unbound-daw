use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ChannelId(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InsertSlotId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PortPairId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RoutingMode {
    Mono,
    Stereo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PingState {
    Idle,
    Measuring,
    Measured,
    Failed,
    Stale,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HardwareInsertConfig {
    pub channel_id: ChannelId,
    pub slot_id: InsertSlotId,
    pub send_port: PortPairId,
    pub return_port: PortPairId,
    pub routing_mode: RoutingMode,
    pub sample_rate_hz: u32,
    pub buffer_size_frames: u32,
    pub dry_wet_ratio_bps: u16,
    pub send_gain_millidb: i32,
    pub return_gain_millidb: i32,
    pub bypass: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PingSampleConfig {
    pub pulse_amplitude_dbfs_hundredths: i32,
    pub max_window_frames: u64,
    pub min_snr_db_tenths: i32,
    pub averaging_rounds: u8,
}

impl Default for PingSampleConfig {
    fn default() -> Self {
        Self {
            pulse_amplitude_dbfs_hundredths: -600,
            max_window_frames: 96_000,
            min_snr_db_tenths: 180,
            averaging_rounds: 3,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PingRoundSample {
    pub detected_frames: u64,
    pub peak_ppm: u32,
    pub noise_floor_ppm: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PingMeasurement {
    pub measured_round_trip_frames: u64,
    pub confidence_bps: u16,
    pub peak_amplitude_ppm: u32,
    pub noise_floor_ppm: u32,
    pub snr_db_tenths: i32,
    pub measured_sample_rate_hz: u32,
    pub measured_buffer_size_frames: u32,
    pub rounds_completed: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ManualDelayOffset {
    pub frames: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DelayCompensationPlan {
    pub raw_ping_frames: u64,
    pub manual_offset_frames: i64,
    pub effective_wet_delay_frames: u64,
    pub dry_path_compensation_frames: u64,
    pub pdc_contribution_frames: u64,
    pub clamped: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PingAuditKind {
    Registered,
    Unregistered,
    PingStarted,
    PingRoundRecorded,
    PingMeasured,
    PingFailed,
    PingAborted,
    ManualOffsetUpdated,
    BypassToggled,
    MarkedStale,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PingAuditEvent {
    pub seq: u64,
    pub channel_id: ChannelId,
    pub slot_id: InsertSlotId,
    pub kind: PingAuditKind,
    pub detail_frames: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HardwareInsertEntry {
    pub config: HardwareInsertConfig,
    pub state: PingState,
    pub last_measurement: Option<PingMeasurement>,
    pub manual_offset: ManualDelayOffset,
    pub pending_rounds: Vec<PingRoundSample>,
    pub active_ping_config: Option<PingSampleConfig>,
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PingError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidBufferSize {
        frames: u32,
    },
    InvalidPortPair {
        port_id: u32,
    },
    FeedbackLoopDetected {
        port_id: u32,
    },
    PortConflict {
        port_id: u32,
    },
    InvalidGain {
        millidb: i32,
    },
    InvalidDryWetRatio {
        bps: u16,
    },
    InvalidPulseAmplitude {
        dbfs_hundredths: i32,
    },
    InvalidWindow {
        frames: u64,
    },
    InvalidAveragingRounds {
        rounds: u8,
    },
    InvalidSnrThreshold {
        db_tenths: i32,
    },
    SlotAlreadyExists {
        channel_id: u64,
        slot_id: u32,
    },
    SlotNotFound {
        channel_id: u64,
        slot_id: u32,
    },
    AlreadyMeasuring {
        channel_id: u64,
        slot_id: u32,
    },
    NotMeasuring {
        channel_id: u64,
        slot_id: u32,
    },
    NoValidPulseDetected,
    SnrTooLow {
        actual_tenths: i32,
        required_tenths: i32,
    },
    OutOfWindow {
        detected_frames: u64,
        max_window_frames: u64,
    },
    RoundCountMismatch {
        actual: usize,
        required: usize,
    },
    OffsetOutOfRange {
        offset_frames: i64,
        limit_frames: i64,
    },
    NegativeEffectiveDelay {
        raw_frames: u64,
        offset_frames: i64,
    },
    MeasurementStale {
        channel_id: u64,
        slot_id: u32,
    },
    SampleRateMismatch {
        target_hz: u32,
        actual_hz: u32,
    },
    BufferSizeMismatch {
        target_frames: u32,
        actual_frames: u32,
    },
    ZeroConfidence,
}

impl fmt::Display for PingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "不支持的采样率：{rate_hz} Hz")
            }
            Self::InvalidBufferSize { frames } => {
                write!(f, "无效的缓冲大小：{frames} 采样帧")
            }
            Self::InvalidPortPair { port_id } => {
                write!(f, "无效的硬件端口编号：{port_id}")
            }
            Self::FeedbackLoopDetected { port_id } => {
                write!(f, "检测到发送与返回端口回环冲突：端口 {port_id}")
            }
            Self::PortConflict { port_id } => {
                write!(f, "硬件端口已被其他外部插入槽位占用：端口 {port_id}")
            }
            Self::InvalidGain { millidb } => {
                write!(f, "增益超出允许范围：{millidb} 毫分贝")
            }
            Self::InvalidDryWetRatio { bps } => {
                write!(f, "干湿比超出有效范围：{bps} 基点")
            }
            Self::InvalidPulseAmplitude { dbfs_hundredths } => {
                write!(
                    f,
                    "测距脉冲电平超出允许范围：{dbfs_hundredths} 百分之一分贝"
                )
            }
            Self::InvalidWindow { frames } => {
                write!(f, "测距窗口长度无效：{frames} 采样帧")
            }
            Self::InvalidAveragingRounds { rounds } => {
                write!(f, "测距平均轮数无效：{rounds} 轮")
            }
            Self::InvalidSnrThreshold { db_tenths } => {
                write!(f, "信噪比门限无效：{db_tenths} 十分之一分贝")
            }
            Self::SlotAlreadyExists {
                channel_id,
                slot_id,
            } => {
                write!(f, "通道 {channel_id} 的插入槽位 {slot_id} 已存在")
            }
            Self::SlotNotFound {
                channel_id,
                slot_id,
            } => {
                write!(f, "未找到通道 {channel_id} 的插入槽位 {slot_id}")
            }
            Self::AlreadyMeasuring {
                channel_id,
                slot_id,
            } => {
                write!(f, "通道 {channel_id} 的插入槽位 {slot_id} 正在执行往返测距")
            }
            Self::NotMeasuring {
                channel_id,
                slot_id,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的插入槽位 {slot_id} 当前未处于测距状态"
                )
            }
            Self::NoValidPulseDetected => write!(f, "未检测到有效的返回脉冲信号"),
            Self::SnrTooLow {
                actual_tenths,
                required_tenths,
            } => {
                write!(
                    f,
                    "脉冲信噪比不足：当前 {actual_tenths} 十分之一分贝，要求至少 {required_tenths} 十分之一分贝"
                )
            }
            Self::OutOfWindow {
                detected_frames,
                max_window_frames,
            } => {
                write!(
                    f,
                    "往返延迟 {detected_frames} 采样帧超出测距窗口上限 {max_window_frames} 采样帧"
                )
            }
            Self::RoundCountMismatch { actual, required } => {
                write!(
                    f,
                    "测距采样轮次不匹配：已采集 {actual} 轮，需要 {required} 轮"
                )
            }
            Self::OffsetOutOfRange {
                offset_frames,
                limit_frames,
            } => {
                write!(
                    f,
                    "手动延迟偏移 {offset_frames} 采样帧超出允许范围 ±{limit_frames} 采样帧"
                )
            }
            Self::NegativeEffectiveDelay {
                raw_frames,
                offset_frames,
            } => {
                write!(
                    f,
                    "补偿后有效延迟为负值：原始 {raw_frames} 帧，手动偏移 {offset_frames} 帧"
                )
            }
            Self::MeasurementStale {
                channel_id,
                slot_id,
            } => {
                write!(
                    f,
                    "通道 {channel_id} 的插入槽位 {slot_id} 测距结果已过期，需重新测距"
                )
            }
            Self::SampleRateMismatch {
                target_hz,
                actual_hz,
            } => {
                write!(f, "采样率不一致：目标 {target_hz} Hz，实际 {actual_hz} Hz")
            }
            Self::BufferSizeMismatch {
                target_frames,
                actual_frames,
            } => {
                write!(
                    f,
                    "缓冲大小不一致：目标 {target_frames} 采样帧，实际 {actual_frames} 采样帧"
                )
            }
            Self::ZeroConfidence => write!(f, "测距结果置信度为零，无法用于延迟补偿"),
        }
    }
}

impl std::error::Error for PingError {}

#[derive(Clone, Debug)]
pub struct HardwareInsertRegistry {
    entries: BTreeMap<(ChannelId, InsertSlotId), HardwareInsertEntry>,
    active_ports: BTreeSet<u32>,
    max_manual_offset_frames: i64,
    max_pdc_frames: u64,
    audit_log: Vec<PingAuditEvent>,
    next_seq: u64,
}

impl HardwareInsertRegistry {
    pub fn new(max_manual_offset_frames: i64, max_pdc_frames: u64) -> Self {
        let clamped_offset = max_manual_offset_frames.max(0);
        Self {
            entries: BTreeMap::new(),
            active_ports: BTreeSet::new(),
            max_manual_offset_frames: clamped_offset,
            max_pdc_frames,
            audit_log: Vec::new(),
            next_seq: 1,
        }
    }

    pub fn validate_signal_loop(
        &self,
        send_port: PortPairId,
        return_port: PortPairId,
    ) -> Result<(), PingError> {
        if send_port.0 == 0 {
            return Err(PingError::InvalidPortPair {
                port_id: send_port.0,
            });
        }
        if return_port.0 == 0 {
            return Err(PingError::InvalidPortPair {
                port_id: return_port.0,
            });
        }
        if send_port.0 == return_port.0 {
            return Err(PingError::FeedbackLoopDetected {
                port_id: send_port.0,
            });
        }
        Ok(())
    }

    pub fn register_insert(&mut self, config: HardwareInsertConfig) -> Result<(), PingError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_buffer_size(config.buffer_size_frames)?;
        self.validate_signal_loop(config.send_port, config.return_port)?;
        validate_gain(config.send_gain_millidb)?;
        validate_gain(config.return_gain_millidb)?;
        if config.dry_wet_ratio_bps > 10_000 {
            return Err(PingError::InvalidDryWetRatio {
                bps: config.dry_wet_ratio_bps,
            });
        }
        let key = (config.channel_id, config.slot_id);
        if self.entries.contains_key(&key) {
            return Err(PingError::SlotAlreadyExists {
                channel_id: config.channel_id.0,
                slot_id: config.slot_id.0,
            });
        }
        if self.active_ports.contains(&config.send_port.0) {
            return Err(PingError::PortConflict {
                port_id: config.send_port.0,
            });
        }
        if self.active_ports.contains(&config.return_port.0) {
            return Err(PingError::PortConflict {
                port_id: config.return_port.0,
            });
        }
        self.active_ports.insert(config.send_port.0);
        self.active_ports.insert(config.return_port.0);
        self.entries.insert(
            key,
            HardwareInsertEntry {
                config,
                state: PingState::Idle,
                last_measurement: None,
                manual_offset: ManualDelayOffset { frames: 0 },
                pending_rounds: Vec::new(),
                active_ping_config: None,
                revision: 1,
            },
        );
        self.push_audit(
            config.channel_id,
            config.slot_id,
            PingAuditKind::Registered,
            0,
        );
        Ok(())
    }

    pub fn unregister_insert(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
    ) -> Result<HardwareInsertEntry, PingError> {
        let key = (channel_id, slot_id);
        let removed = self.entries.remove(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        self.active_ports.remove(&removed.config.send_port.0);
        self.active_ports.remove(&removed.config.return_port.0);
        self.push_audit(channel_id, slot_id, PingAuditKind::Unregistered, 0);
        Ok(removed)
    }

    pub fn begin_ping(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        ping_cfg: PingSampleConfig,
    ) -> Result<(), PingError> {
        validate_ping_config(&ping_cfg)?;
        let key = (channel_id, slot_id);
        let entry = self.entries.get_mut(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        if entry.state == PingState::Measuring {
            return Err(PingError::AlreadyMeasuring {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            });
        }
        entry.state = PingState::Measuring;
        entry.pending_rounds.clear();
        entry.active_ping_config = Some(ping_cfg);
        entry.revision = entry.revision.saturating_add(1);
        self.push_audit(
            channel_id,
            slot_id,
            PingAuditKind::PingStarted,
            i64::from(ping_cfg.averaging_rounds),
        );
        Ok(())
    }

    pub fn record_ping_round(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        sample: PingRoundSample,
    ) -> Result<(), PingError> {
        let key = (channel_id, slot_id);
        let entry = self.entries.get_mut(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        if entry.state != PingState::Measuring {
            return Err(PingError::NotMeasuring {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            });
        }
        entry.pending_rounds.push(sample);
        entry.revision = entry.revision.saturating_add(1);
        self.push_audit(
            channel_id,
            slot_id,
            PingAuditKind::PingRoundRecorded,
            clamp_u64_to_i64(sample.detected_frames),
        );
        Ok(())
    }

    pub fn finalize_ping(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
    ) -> Result<PingMeasurement, PingError> {
        let key = (channel_id, slot_id);
        let (ping_cfg, rounds, sample_rate_hz, buffer_size_frames) = {
            let entry = self.entries.get(&key).ok_or(PingError::SlotNotFound {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            })?;
            if entry.state != PingState::Measuring {
                return Err(PingError::NotMeasuring {
                    channel_id: channel_id.0,
                    slot_id: slot_id.0,
                });
            }
            let cfg = entry.active_ping_config.ok_or(PingError::NotMeasuring {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            })?;
            (
                cfg,
                entry.pending_rounds.clone(),
                entry.config.sample_rate_hz,
                entry.config.buffer_size_frames,
            )
        };

        let required = usize::from(ping_cfg.averaging_rounds);
        if rounds.len() != required {
            self.mark_failed(channel_id, slot_id);
            return Err(PingError::RoundCountMismatch {
                actual: rounds.len(),
                required,
            });
        }

        let mut frame_values = Vec::with_capacity(rounds.len());
        let mut min_peak = u32::MAX;
        let mut max_noise = 0_u32;
        for sample in &rounds {
            if sample.peak_ppm == 0 {
                self.mark_failed(channel_id, slot_id);
                return Err(PingError::NoValidPulseDetected);
            }
            if sample.detected_frames > ping_cfg.max_window_frames {
                self.mark_failed(channel_id, slot_id);
                return Err(PingError::OutOfWindow {
                    detected_frames: sample.detected_frames,
                    max_window_frames: ping_cfg.max_window_frames,
                });
            }
            frame_values.push(sample.detected_frames);
            min_peak = min_peak.min(sample.peak_ppm);
            max_noise = max_noise.max(sample.noise_floor_ppm);
        }

        let snr_db_tenths = compute_snr_db_tenths(min_peak, max_noise);
        if snr_db_tenths < ping_cfg.min_snr_db_tenths {
            self.mark_failed(channel_id, slot_id);
            return Err(PingError::SnrTooLow {
                actual_tenths: snr_db_tenths,
                required_tenths: ping_cfg.min_snr_db_tenths,
            });
        }

        frame_values.sort_unstable();
        let median_frames = if frame_values.len() % 2 == 1 {
            frame_values[frame_values.len() / 2]
        } else {
            let hi = frame_values[frame_values.len() / 2];
            let lo = frame_values[frame_values.len() / 2 - 1];
            lo + (hi - lo) / 2
        };

        let first = match frame_values.first() {
            Some(&v) => v,
            None => 0,
        };
        let last = match frame_values.last() {
            Some(&v) => v,
            None => 0,
        };
        let spread = last.saturating_sub(first);
        let confidence_bps = compute_confidence_bps(snr_db_tenths, spread);
        if confidence_bps == 0 {
            self.mark_failed(channel_id, slot_id);
            return Err(PingError::ZeroConfidence);
        }

        let measurement = PingMeasurement {
            measured_round_trip_frames: median_frames,
            confidence_bps,
            peak_amplitude_ppm: min_peak,
            noise_floor_ppm: max_noise,
            snr_db_tenths,
            measured_sample_rate_hz: sample_rate_hz,
            measured_buffer_size_frames: buffer_size_frames,
            rounds_completed: ping_cfg.averaging_rounds,
        };

        if let Some(entry) = self.entries.get_mut(&key) {
            entry.state = PingState::Measured;
            entry.last_measurement = Some(measurement);
            entry.pending_rounds.clear();
            entry.active_ping_config = None;
            entry.revision = entry.revision.saturating_add(1);
        }
        self.push_audit(
            channel_id,
            slot_id,
            PingAuditKind::PingMeasured,
            clamp_u64_to_i64(median_frames),
        );
        Ok(measurement)
    }

    pub fn abort_ping(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
    ) -> Result<(), PingError> {
        let key = (channel_id, slot_id);
        let entry = self.entries.get_mut(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        if entry.state != PingState::Measuring {
            return Err(PingError::NotMeasuring {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            });
        }
        entry.state = if entry.last_measurement.is_some() {
            PingState::Measured
        } else {
            PingState::Idle
        };
        entry.pending_rounds.clear();
        entry.active_ping_config = None;
        entry.revision = entry.revision.saturating_add(1);
        self.push_audit(channel_id, slot_id, PingAuditKind::PingAborted, 0);
        Ok(())
    }

    pub fn set_manual_offset(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        offset: ManualDelayOffset,
    ) -> Result<(), PingError> {
        if offset.frames.abs() > self.max_manual_offset_frames {
            return Err(PingError::OffsetOutOfRange {
                offset_frames: offset.frames,
                limit_frames: self.max_manual_offset_frames,
            });
        }
        let key = (channel_id, slot_id);
        let entry = self.entries.get_mut(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        entry.manual_offset = offset;
        entry.revision = entry.revision.saturating_add(1);
        self.push_audit(
            channel_id,
            slot_id,
            PingAuditKind::ManualOffsetUpdated,
            offset.frames,
        );
        Ok(())
    }

    pub fn set_bypass(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        bypass: bool,
    ) -> Result<(), PingError> {
        let key = (channel_id, slot_id);
        let entry = self.entries.get_mut(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        entry.config.bypass = bypass;
        entry.revision = entry.revision.saturating_add(1);
        self.push_audit(
            channel_id,
            slot_id,
            PingAuditKind::BypassToggled,
            if bypass { 1 } else { 0 },
        );
        Ok(())
    }

    pub fn notify_audio_format_changed(
        &mut self,
        new_sample_rate_hz: u32,
        new_buffer_size_frames: u32,
    ) -> Result<Vec<(ChannelId, InsertSlotId)>, PingError> {
        validate_sample_rate(new_sample_rate_hz)?;
        validate_buffer_size(new_buffer_size_frames)?;
        let mut stale_slots = Vec::new();
        for (&(channel_id, slot_id), entry) in &mut self.entries {
            let rate_changed = entry.config.sample_rate_hz != new_sample_rate_hz;
            let buf_changed = entry.config.buffer_size_frames != new_buffer_size_frames;
            if rate_changed || buf_changed {
                entry.config.sample_rate_hz = new_sample_rate_hz;
                entry.config.buffer_size_frames = new_buffer_size_frames;
                if entry.state == PingState::Measured || entry.state == PingState::Measuring {
                    entry.state = PingState::Stale;
                    entry.pending_rounds.clear();
                    entry.active_ping_config = None;
                    stale_slots.push((channel_id, slot_id));
                }
                entry.revision = entry.revision.saturating_add(1);
            }
        }
        for &(channel_id, slot_id) in &stale_slots {
            self.push_audit(channel_id, slot_id, PingAuditKind::MarkedStale, 0);
        }
        Ok(stale_slots)
    }

    pub fn compute_delay_compensation(
        &self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
    ) -> Result<DelayCompensationPlan, PingError> {
        let key = (channel_id, slot_id);
        let entry = self.entries.get(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        if entry.config.bypass {
            return Ok(DelayCompensationPlan {
                raw_ping_frames: 0,
                manual_offset_frames: entry.manual_offset.frames,
                effective_wet_delay_frames: 0,
                dry_path_compensation_frames: 0,
                pdc_contribution_frames: 0,
                clamped: false,
            });
        }
        if entry.state == PingState::Stale {
            return Err(PingError::MeasurementStale {
                channel_id: channel_id.0,
                slot_id: slot_id.0,
            });
        }
        let raw_ping_frames = match entry.last_measurement {
            Some(m) => {
                if m.measured_sample_rate_hz != entry.config.sample_rate_hz {
                    return Err(PingError::SampleRateMismatch {
                        target_hz: entry.config.sample_rate_hz,
                        actual_hz: m.measured_sample_rate_hz,
                    });
                }
                if m.measured_buffer_size_frames != entry.config.buffer_size_frames {
                    return Err(PingError::BufferSizeMismatch {
                        target_frames: entry.config.buffer_size_frames,
                        actual_frames: m.measured_buffer_size_frames,
                    });
                }
                m.measured_round_trip_frames
            }
            None => 0,
        };
        let signed_raw = i128::from(raw_ping_frames);
        let signed_offset = i128::from(entry.manual_offset.frames);
        let combined = signed_raw + signed_offset;
        if combined < 0 {
            return Err(PingError::NegativeEffectiveDelay {
                raw_frames: raw_ping_frames,
                offset_frames: entry.manual_offset.frames,
            });
        }
        let uncapped = match u64::try_from(combined) {
            Ok(v) => v,
            Err(_) => u64::MAX,
        };
        let (effective_wet_delay_frames, clamped) = if uncapped > self.max_pdc_frames {
            (self.max_pdc_frames, true)
        } else {
            (uncapped, false)
        };
        let dry_path_compensation_frames = if entry.config.dry_wet_ratio_bps < 10_000 {
            effective_wet_delay_frames
        } else {
            0
        };
        Ok(DelayCompensationPlan {
            raw_ping_frames,
            manual_offset_frames: entry.manual_offset.frames,
            effective_wet_delay_frames,
            dry_path_compensation_frames,
            pdc_contribution_frames: effective_wet_delay_frames,
            clamped,
        })
    }

    pub fn compute_channel_pdc_frames(&self, channel_id: ChannelId) -> u64 {
        let mut total = 0_u64;
        for (&(cid, slot_id), _) in &self.entries {
            if cid == channel_id {
                if let Ok(plan) = self.compute_delay_compensation(cid, slot_id) {
                    total = total.saturating_add(plan.pdc_contribution_frames);
                }
            }
        }
        total.min(self.max_pdc_frames)
    }

    pub fn evaluate_drift_warning(
        &self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        latest_round_frames: u64,
        tolerance_frames: u64,
    ) -> Result<bool, PingError> {
        let key = (channel_id, slot_id);
        let entry = self.entries.get(&key).ok_or(PingError::SlotNotFound {
            channel_id: channel_id.0,
            slot_id: slot_id.0,
        })?;
        let Some(measurement) = entry.last_measurement else {
            return Ok(false);
        };
        let diff = measurement
            .measured_round_trip_frames
            .abs_diff(latest_round_frames);
        Ok(diff > tolerance_frames)
    }

    pub fn entry(
        &self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
    ) -> Option<&HardwareInsertEntry> {
        self.entries.get(&(channel_id, slot_id))
    }

    pub fn audit_trail(&self) -> &[PingAuditEvent] {
        &self.audit_log
    }

    pub fn active_port_count(&self) -> usize {
        self.active_ports.len()
    }

    fn mark_failed(&mut self, channel_id: ChannelId, slot_id: InsertSlotId) {
        if let Some(entry) = self.entries.get_mut(&(channel_id, slot_id)) {
            entry.state = PingState::Failed;
            entry.pending_rounds.clear();
            entry.active_ping_config = None;
            entry.revision = entry.revision.saturating_add(1);
        }
        self.push_audit(channel_id, slot_id, PingAuditKind::PingFailed, 0);
    }

    fn push_audit(
        &mut self,
        channel_id: ChannelId,
        slot_id: InsertSlotId,
        kind: PingAuditKind,
        detail_frames: i64,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(PingAuditEvent {
            seq,
            channel_id,
            slot_id,
            kind,
            detail_frames,
        });
    }
}

pub fn frames_to_microseconds(frames: u64, sample_rate_hz: u32) -> Option<u64> {
    if sample_rate_hz == 0 {
        return None;
    }
    let num = u128::from(frames).saturating_mul(1_000_000);
    let den = u128::from(sample_rate_hz);
    u64::try_from(num / den).ok()
}

fn clamp_u64_to_i64(value: u64) -> i64 {
    match i64::try_from(value) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    }
}

fn validate_sample_rate(rate_hz: u32) -> Result<(), PingError> {
    match rate_hz {
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 => Ok(()),
        _ => Err(PingError::InvalidSampleRate { rate_hz }),
    }
}

fn validate_buffer_size(frames: u32) -> Result<(), PingError> {
    if frames >= 32 && frames <= 8_192 && frames.is_power_of_two() {
        Ok(())
    } else {
        Err(PingError::InvalidBufferSize { frames })
    }
}

fn validate_gain(millidb: i32) -> Result<(), PingError> {
    if (-60_000..=24_000).contains(&millidb) {
        Ok(())
    } else {
        Err(PingError::InvalidGain { millidb })
    }
}

fn validate_ping_config(cfg: &PingSampleConfig) -> Result<(), PingError> {
    if !(-4_800..=0).contains(&cfg.pulse_amplitude_dbfs_hundredths) {
        return Err(PingError::InvalidPulseAmplitude {
            dbfs_hundredths: cfg.pulse_amplitude_dbfs_hundredths,
        });
    }
    if cfg.max_window_frames == 0 || cfg.max_window_frames > 1_920_000 {
        return Err(PingError::InvalidWindow {
            frames: cfg.max_window_frames,
        });
    }
    if cfg.averaging_rounds == 0 || cfg.averaging_rounds > 16 {
        return Err(PingError::InvalidAveragingRounds {
            rounds: cfg.averaging_rounds,
        });
    }
    if !(60..=960).contains(&cfg.min_snr_db_tenths) {
        return Err(PingError::InvalidSnrThreshold {
            db_tenths: cfg.min_snr_db_tenths,
        });
    }
    Ok(())
}

fn compute_snr_db_tenths(peak_ppm: u32, noise_floor_ppm: u32) -> i32 {
    let floor = noise_floor_ppm.max(1);
    let ratio = f64::from(peak_ppm) / f64::from(floor);
    if ratio <= 1.0 {
        return 0;
    }
    let db = 20.0 * ratio.log10();
    (db * 10.0).round() as i32
}

fn compute_confidence_bps(snr_db_tenths: i32, spread_frames: u64) -> u16 {
    if snr_db_tenths <= 0 {
        return 0;
    }
    let snr_clamped = match u32::try_from(snr_db_tenths.min(600)) {
        Ok(v) => v,
        Err(_) => 0,
    };
    let snr_bonus = snr_clamped * 16;
    let base = 400_u32.saturating_add(snr_bonus).min(10_000);
    let jitter_penalty = match u32::try_from(spread_frames.saturating_mul(25)) {
        Ok(v) => v,
        Err(_) => 10_000,
    };
    let value = base.saturating_sub(jitter_penalty).min(10_000);
    match u16::try_from(value) {
        Ok(v) => v,
        Err(_) => 10_000,
    }
}

#[cfg(test)]
mod tests;
