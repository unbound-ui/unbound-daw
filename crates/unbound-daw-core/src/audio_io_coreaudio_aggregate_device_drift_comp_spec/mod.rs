use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockDomain {
    InternalCrystal,
    WordClockBnc,
    SpdifOptical,
    AdatOptical,
    PtpNetwork,
}

impl ClockDomain {
    pub fn rank(self) -> u8 {
        match self {
            Self::WordClockBnc => 5,
            Self::PtpNetwork => 4,
            Self::AdatOptical => 3,
            Self::SpdifOptical => 2,
            Self::InternalCrystal => 1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InternalCrystal => "内部晶振",
            Self::WordClockBnc => "字时钟 BNC",
            Self::SpdifOptical => "S/PDIF 光纤",
            Self::AdatOptical => "ADAT 光纤",
            Self::PtpNetwork => "PTP 网络时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubDeviceRole {
    Master,
    FollowerDriftComp,
    FollowerHardwareLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DriftCompAlgorithm {
    None,
    AdaptiveLinear,
    PolyphaseCubic,
    WindowedSinc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DriftQualityTier {
    LowLatency,
    Balanced,
    Mastering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MasterSwitchReason {
    UserRequested,
    MasterDisconnected,
    ClockSignalLost,
    ExcessiveJitter,
    SampleRateMismatch,
}

impl MasterSwitchReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UserRequested => "用户主动切换",
            Self::MasterDisconnected => "主设备断开连接",
            Self::ClockSignalLost => "主时钟信号丢失",
            Self::ExcessiveJitter => "主时钟抖动超限",
            Self::SampleRateMismatch => "主设备采样率不一致",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateSubDevice {
    pub device_id: String,
    pub display_name: String,
    pub clock_domain: ClockDomain,
    pub role: SubDeviceRole,
    pub nominal_sample_rate_hz: u32,
    pub measured_sample_rate_hz: f64,
    pub input_channels: u16,
    pub output_channels: u16,
    pub safety_offset_frames: u32,
    pub buffer_size_frames: u32,
    pub online: bool,
    pub hardware_locked: bool,
    pub clock_priority: u8,
    pub jitter_ppm: f64,
}

impl AggregateSubDevice {
    pub fn is_master_eligible(&self, target_rate_hz: u32, max_jitter_ppm: f64) -> bool {
        self.online
            && self.nominal_sample_rate_hz == target_rate_hz
            && self.jitter_ppm.is_finite()
            && self.jitter_ppm >= 0.0
            && self.jitter_ppm <= max_jitter_ppm
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCompConfig {
    pub algorithm: DriftCompAlgorithm,
    pub quality_tier: DriftQualityTier,
    pub max_compensation_ppm: f64,
    pub max_master_jitter_ppm: f64,
    pub switch_hysteresis_ms: u32,
    pub measurement_window_frames: u32,
    pub smoothing_alpha: f64,
    pub auto_failover_enabled: bool,
    pub preferred_master_id: Option<String>,
}

impl DriftCompConfig {
    pub fn default_balanced() -> Self {
        Self {
            algorithm: DriftCompAlgorithm::PolyphaseCubic,
            quality_tier: DriftQualityTier::Balanced,
            max_compensation_ppm: 500.0,
            max_master_jitter_ppm: 25.0,
            switch_hysteresis_ms: 200,
            measurement_window_frames: 4096,
            smoothing_alpha: 0.15,
            auto_failover_enabled: true,
            preferred_master_id: None,
        }
    }

    pub fn validate(&self) -> Result<(), AggregateDriftError> {
        if !self.max_compensation_ppm.is_finite()
            || self.max_compensation_ppm <= 0.0
            || self.max_compensation_ppm > 2000.0
        {
            return Err(AggregateDriftError::InvalidConfig {
                reason: "最大漂移补偿范围必须在 (0, 2000] ppm 之间".to_string(),
            });
        }
        if !self.max_master_jitter_ppm.is_finite()
            || self.max_master_jitter_ppm <= 0.0
            || self.max_master_jitter_ppm > 500.0
        {
            return Err(AggregateDriftError::InvalidConfig {
                reason: "主时钟最大允许抖动必须在 (0, 500] ppm 之间".to_string(),
            });
        }
        if self.measurement_window_frames < 128 || self.measurement_window_frames > 192_000 {
            return Err(AggregateDriftError::InvalidConfig {
                reason: "漂移测量窗口帧数必须在 128 到 192000 之间".to_string(),
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(AggregateDriftError::InvalidConfig {
                reason: "漂移平滑系数必须在 (0, 1] 之间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCompState {
    pub sub_device_id: String,
    pub enabled: bool,
    pub measured_drift_ppm: f64,
    pub smoothed_ratio: f64,
    pub accumulated_drift_frames: f64,
    pub compensation_latency_frames: u32,
    pub locked: bool,
    pub stall_events: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterClockSwitchEvent {
    pub sequence: u64,
    pub previous_master_id: Option<String>,
    pub new_master_id: String,
    pub reason: MasterSwitchReason,
    pub timestamp_ns: u64,
    pub expected_glitch_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateTopologySnapshot {
    pub aggregate_id: String,
    pub nominal_sample_rate_hz: u32,
    pub master_device_id: String,
    pub active_sub_devices: BTreeMap<String, AggregateSubDevice>,
    pub drift_states: BTreeMap<String, DriftCompState>,
    pub switch_history: Vec<MasterClockSwitchEvent>,
    pub next_sequence: u64,
    pub locked_device_ids: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftAuditReport {
    pub total_sub_devices: usize,
    pub online_sub_devices: usize,
    pub compensated_devices: usize,
    pub hardware_locked_devices: usize,
    pub max_abs_drift_ppm: f64,
    pub max_jitter_ppm: f64,
    pub total_compensation_latency_frames: u32,
    pub requires_master_failover: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AggregateDriftError {
    EmptyAggregateId,
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidConfig {
        reason: String,
    },
    EmptySubDevices,
    DuplicateDeviceId {
        device_id: String,
    },
    DeviceNotFound {
        device_id: String,
    },
    DeviceOffline {
        device_id: String,
    },
    NoEligibleMaster,
    SampleRateMismatch {
        master_hz: u32,
        device_id: String,
        device_hz: u32,
    },
    DriftOutOfRange {
        device_id: String,
        drift_ppm: f64,
        max_ppm: f64,
    },
    MasterCannotEnableDriftComp {
        device_id: String,
    },
    InvalidMeasurement {
        device_id: String,
        measured_hz: f64,
    },
    InvalidFrameCount {
        frames: u32,
    },
    SwitchHysteresisActive {
        remaining_ms: u32,
    },
    InvalidJitterValue {
        device_id: String,
        jitter_ppm: f64,
    },
}

impl fmt::Display for AggregateDriftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAggregateId => write!(f, "聚合设备标识不能为空"),
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "不支持的标称采样率: {rate_hz} Hz")
            }
            Self::InvalidConfig { reason } => write!(f, "漂移补偿配置无效: {reason}"),
            Self::EmptySubDevices => write!(f, "聚合设备至少需要一个子设备"),
            Self::DuplicateDeviceId { device_id } => {
                write!(f, "存在重复的子设备标识: {device_id}")
            }
            Self::DeviceNotFound { device_id } => {
                write!(f, "未找到指定子设备: {device_id}")
            }
            Self::DeviceOffline { device_id } => {
                write!(f, "子设备当前离线，无法作为主时钟: {device_id}")
            }
            Self::NoEligibleMaster => write!(f, "没有符合条件的可选主时钟子设备"),
            Self::SampleRateMismatch {
                master_hz,
                device_id,
                device_hz,
            } => write!(
                f,
                "子设备 {device_id} 标称采样率 ({device_hz} Hz) 与主时钟 ({master_hz} Hz) 不一致"
            ),
            Self::DriftOutOfRange {
                device_id,
                drift_ppm,
                max_ppm,
            } => write!(
                f,
                "子设备 {device_id} 采样率漂移 {drift_ppm:.2} ppm 超出上限 {max_ppm:.2} ppm"
            ),
            Self::MasterCannotEnableDriftComp { device_id } => {
                write!(f, "主时钟设备 {device_id} 不允许启用从设备漂移补偿")
            }
            Self::InvalidMeasurement {
                device_id,
                measured_hz,
            } => write!(f, "子设备 {device_id} 的实测采样率无效: {measured_hz}"),
            Self::InvalidFrameCount { frames } => {
                write!(f, "测量周期帧数无效: {frames}")
            }
            Self::SwitchHysteresisActive { remaining_ms } => {
                write!(f, "主时钟切换处于防抖冷却期，剩余 {remaining_ms} 毫秒")
            }
            Self::InvalidJitterValue {
                device_id,
                jitter_ppm,
            } => write!(f, "子设备 {device_id} 抖动值无效: {jitter_ppm}"),
        }
    }
}

impl std::error::Error for AggregateDriftError {}

pub fn is_supported_sample_rate(rate_hz: u32) -> bool {
    matches!(
        rate_hz,
        44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000 | 352_800 | 384_000
    )
}

pub fn compute_drift_ppm(nominal_hz: u32, measured_hz: f64) -> Result<f64, AggregateDriftError> {
    if !is_supported_sample_rate(nominal_hz) {
        return Err(AggregateDriftError::InvalidSampleRate {
            rate_hz: nominal_hz,
        });
    }
    if !measured_hz.is_finite() || measured_hz <= 0.0 {
        return Err(AggregateDriftError::InvalidMeasurement {
            device_id: "unknown".to_string(),
            measured_hz,
        });
    }
    let nominal = f64::from(nominal_hz);
    Ok(((measured_hz - nominal) / nominal) * 1_000_000.0)
}

pub fn compute_resample_ratio(drift_ppm: f64) -> f64 {
    1.0 + (drift_ppm / 1_000_000.0)
}

pub fn estimate_compensation_latency_frames(
    algorithm: DriftCompAlgorithm,
    quality: DriftQualityTier,
) -> u32 {
    match (algorithm, quality) {
        (DriftCompAlgorithm::None, _) => 0,
        (DriftCompAlgorithm::AdaptiveLinear, DriftQualityTier::LowLatency) => 8,
        (DriftCompAlgorithm::AdaptiveLinear, DriftQualityTier::Balanced) => 16,
        (DriftCompAlgorithm::AdaptiveLinear, DriftQualityTier::Mastering) => 32,
        (DriftCompAlgorithm::PolyphaseCubic, DriftQualityTier::LowLatency) => 24,
        (DriftCompAlgorithm::PolyphaseCubic, DriftQualityTier::Balanced) => 48,
        (DriftCompAlgorithm::PolyphaseCubic, DriftQualityTier::Mastering) => 96,
        (DriftCompAlgorithm::WindowedSinc, DriftQualityTier::LowLatency) => 64,
        (DriftCompAlgorithm::WindowedSinc, DriftQualityTier::Balanced) => 128,
        (DriftCompAlgorithm::WindowedSinc, DriftQualityTier::Mastering) => 256,
    }
}

#[derive(Debug, Clone)]
pub struct AggregateDriftController {
    aggregate_id: String,
    nominal_sample_rate_hz: u32,
    config: DriftCompConfig,
    master_device_id: String,
    sub_devices: BTreeMap<String, AggregateSubDevice>,
    drift_states: BTreeMap<String, DriftCompState>,
    switch_history: Vec<MasterClockSwitchEvent>,
    next_sequence: u64,
    last_switch_timestamp_ns: Option<u64>,
}

impl AggregateDriftController {
    pub fn new(
        aggregate_id: impl Into<String>,
        nominal_sample_rate_hz: u32,
        config: DriftCompConfig,
        devices: Vec<AggregateSubDevice>,
    ) -> Result<Self, AggregateDriftError> {
        let aggregate_id = aggregate_id.into();
        if aggregate_id.trim().is_empty() {
            return Err(AggregateDriftError::EmptyAggregateId);
        }
        if !is_supported_sample_rate(nominal_sample_rate_hz) {
            return Err(AggregateDriftError::InvalidSampleRate {
                rate_hz: nominal_sample_rate_hz,
            });
        }
        config.validate()?;
        if devices.is_empty() {
            return Err(AggregateDriftError::EmptySubDevices);
        }

        let mut sub_devices = BTreeMap::new();
        for device in devices {
            if sub_devices.contains_key(&device.device_id) {
                return Err(AggregateDriftError::DuplicateDeviceId {
                    device_id: device.device_id,
                });
            }
            if !device.jitter_ppm.is_finite() || device.jitter_ppm < 0.0 {
                return Err(AggregateDriftError::InvalidJitterValue {
                    device_id: device.device_id,
                    jitter_ppm: device.jitter_ppm,
                });
            }
            if !device.measured_sample_rate_hz.is_finite() || device.measured_sample_rate_hz <= 0.0
            {
                return Err(AggregateDriftError::InvalidMeasurement {
                    device_id: device.device_id,
                    measured_hz: device.measured_sample_rate_hz,
                });
            }
            sub_devices.insert(device.device_id.clone(), device);
        }

        let master_device_id =
            pick_best_master(&sub_devices, nominal_sample_rate_hz, &config, None)?;

        let mut controller = Self {
            aggregate_id,
            nominal_sample_rate_hz,
            config,
            master_device_id,
            sub_devices,
            drift_states: BTreeMap::new(),
            switch_history: Vec::new(),
            next_sequence: 1,
            last_switch_timestamp_ns: None,
        };
        controller.recompute_all_roles();
        Ok(controller)
    }

    pub fn active_master_id(&self) -> &str {
        &self.master_device_id
    }

    pub fn nominal_sample_rate_hz(&self) -> u32 {
        self.nominal_sample_rate_hz
    }

    pub fn config(&self) -> &DriftCompConfig {
        &self.config
    }

    pub fn drift_state(&self, device_id: &str) -> Option<&DriftCompState> {
        self.drift_states.get(device_id)
    }

    pub fn switch_history(&self) -> &[MasterClockSwitchEvent] {
        &self.switch_history
    }

    pub fn select_best_master_id(
        &self,
        exclude_id: Option<&str>,
    ) -> Result<String, AggregateDriftError> {
        pick_best_master(
            &self.sub_devices,
            self.nominal_sample_rate_hz,
            &self.config,
            exclude_id,
        )
    }

    pub fn switch_master_clock(
        &mut self,
        target_device_id: &str,
        reason: MasterSwitchReason,
        timestamp_ns: u64,
    ) -> Result<MasterClockSwitchEvent, AggregateDriftError> {
        let target = self.sub_devices.get(target_device_id).ok_or_else(|| {
            AggregateDriftError::DeviceNotFound {
                device_id: target_device_id.to_string(),
            }
        })?;

        if !target.online {
            return Err(AggregateDriftError::DeviceOffline {
                device_id: target_device_id.to_string(),
            });
        }
        if target.nominal_sample_rate_hz != self.nominal_sample_rate_hz {
            return Err(AggregateDriftError::SampleRateMismatch {
                master_hz: self.nominal_sample_rate_hz,
                device_id: target_device_id.to_string(),
                device_hz: target.nominal_sample_rate_hz,
            });
        }

        if reason == MasterSwitchReason::UserRequested
            && let Some(last_ts) = self.last_switch_timestamp_ns
        {
            let hysteresis_ns =
                u64::from(self.config.switch_hysteresis_ms).saturating_mul(1_000_000);
            let elapsed_ns = timestamp_ns.saturating_sub(last_ts);
            if elapsed_ns < hysteresis_ns {
                let remaining_ms = ((hysteresis_ns - elapsed_ns) / 1_000_000) as u32;
                return Err(AggregateDriftError::SwitchHysteresisActive {
                    remaining_ms: remaining_ms.max(1),
                });
            }
        }

        let previous_id = self.master_device_id.clone();
        let glitch_frames = target
            .safety_offset_frames
            .saturating_add(target.buffer_size_frames / 4);
        self.master_device_id = target_device_id.to_string();
        self.last_switch_timestamp_ns = Some(timestamp_ns);
        self.recompute_all_roles();

        let event = MasterClockSwitchEvent {
            sequence: self.next_sequence,
            previous_master_id: Some(previous_id),
            new_master_id: target_device_id.to_string(),
            reason,
            timestamp_ns,
            expected_glitch_frames: glitch_frames,
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.switch_history.push(event.clone());
        Ok(event)
    }

    pub fn set_device_online(
        &mut self,
        device_id: &str,
        online: bool,
        timestamp_ns: u64,
    ) -> Result<Option<MasterClockSwitchEvent>, AggregateDriftError> {
        let device = self.sub_devices.get_mut(device_id).ok_or_else(|| {
            AggregateDriftError::DeviceNotFound {
                device_id: device_id.to_string(),
            }
        })?;
        device.online = online;

        if !online && self.master_device_id == device_id && self.config.auto_failover_enabled {
            let next_master = self.select_best_master_id(Some(device_id))?;
            let event = self.switch_master_clock(
                &next_master,
                MasterSwitchReason::MasterDisconnected,
                timestamp_ns,
            )?;
            return Ok(Some(event));
        }

        self.recompute_all_roles();
        Ok(None)
    }

    pub fn update_device_jitter(
        &mut self,
        device_id: &str,
        jitter_ppm: f64,
    ) -> Result<(), AggregateDriftError> {
        if !jitter_ppm.is_finite() || jitter_ppm < 0.0 {
            return Err(AggregateDriftError::InvalidJitterValue {
                device_id: device_id.to_string(),
                jitter_ppm,
            });
        }
        let device = self.sub_devices.get_mut(device_id).ok_or_else(|| {
            AggregateDriftError::DeviceNotFound {
                device_id: device_id.to_string(),
            }
        })?;
        device.jitter_ppm = jitter_ppm;
        Ok(())
    }

    pub fn evaluate_auto_failover(
        &mut self,
        timestamp_ns: u64,
    ) -> Result<Option<MasterClockSwitchEvent>, AggregateDriftError> {
        if !self.config.auto_failover_enabled {
            return Ok(None);
        }
        let current = self
            .sub_devices
            .get(&self.master_device_id)
            .ok_or_else(|| AggregateDriftError::DeviceNotFound {
                device_id: self.master_device_id.clone(),
            })?;

        let reason = if !current.online {
            Some(MasterSwitchReason::MasterDisconnected)
        } else if current.nominal_sample_rate_hz != self.nominal_sample_rate_hz {
            Some(MasterSwitchReason::SampleRateMismatch)
        } else if current.jitter_ppm > self.config.max_master_jitter_ppm {
            Some(MasterSwitchReason::ExcessiveJitter)
        } else {
            None
        };

        let Some(switch_reason) = reason else {
            return Ok(None);
        };

        let excluded = self.master_device_id.clone();
        let next_master = self.select_best_master_id(Some(&excluded))?;
        let event = self.switch_master_clock(&next_master, switch_reason, timestamp_ns)?;
        Ok(Some(event))
    }

    pub fn update_measured_sample_rate(
        &mut self,
        device_id: &str,
        measured_hz: f64,
        elapsed_frames: u32,
    ) -> Result<DriftCompState, AggregateDriftError> {
        if elapsed_frames == 0 {
            return Err(AggregateDriftError::InvalidFrameCount {
                frames: elapsed_frames,
            });
        }
        if !measured_hz.is_finite() || measured_hz <= 0.0 {
            return Err(AggregateDriftError::InvalidMeasurement {
                device_id: device_id.to_string(),
                measured_hz,
            });
        }
        if !self.sub_devices.contains_key(device_id) {
            return Err(AggregateDriftError::DeviceNotFound {
                device_id: device_id.to_string(),
            });
        }

        let nominal = f64::from(self.nominal_sample_rate_hz);
        let drift_ppm = ((measured_hz - nominal) / nominal) * 1_000_000.0;
        let is_master = self.master_device_id == device_id;

        if is_master && drift_ppm.abs() > 0.001 {
            return Err(AggregateDriftError::MasterCannotEnableDriftComp {
                device_id: device_id.to_string(),
            });
        }

        if drift_ppm.abs() > self.config.max_compensation_ppm {
            if let Some(state) = self.drift_states.get_mut(device_id) {
                state.stall_events = state.stall_events.saturating_add(1);
                state.locked = false;
            }
            return Err(AggregateDriftError::DriftOutOfRange {
                device_id: device_id.to_string(),
                drift_ppm,
                max_ppm: self.config.max_compensation_ppm,
            });
        }

        let mut hardware_locked = false;
        if let Some(device) = self.sub_devices.get_mut(device_id) {
            device.measured_sample_rate_hz = measured_hz;
            hardware_locked = device.hardware_locked;
        }

        let enabled =
            !is_master && !hardware_locked && self.config.algorithm != DriftCompAlgorithm::None;
        let target_ratio = if enabled {
            compute_resample_ratio(drift_ppm)
        } else {
            1.0
        };
        let latency_frames = if enabled {
            estimate_compensation_latency_frames(self.config.algorithm, self.config.quality_tier)
        } else {
            0
        };
        let alpha = self.config.smoothing_alpha;
        let delta_frames = f64::from(elapsed_frames) * (target_ratio - 1.0);

        let entry = self
            .drift_states
            .entry(device_id.to_string())
            .or_insert_with(|| DriftCompState {
                sub_device_id: device_id.to_string(),
                enabled,
                measured_drift_ppm: 0.0,
                smoothed_ratio: 1.0,
                accumulated_drift_frames: 0.0,
                compensation_latency_frames: latency_frames,
                locked: true,
                stall_events: 0,
            });

        entry.enabled = enabled;
        entry.measured_drift_ppm = drift_ppm;
        entry.smoothed_ratio = entry.smoothed_ratio * (1.0 - alpha) + target_ratio * alpha;
        entry.accumulated_drift_frames += delta_frames;
        entry.compensation_latency_frames = latency_frames;
        entry.locked = (entry.smoothed_ratio - target_ratio).abs() < 0.0001;
        Ok(entry.clone())
    }

    pub fn recompute_all_roles(&mut self) {
        let latency =
            estimate_compensation_latency_frames(self.config.algorithm, self.config.quality_tier);
        let nominal = f64::from(self.nominal_sample_rate_hz);

        for (id, device) in &mut self.sub_devices {
            if id == &self.master_device_id {
                device.role = SubDeviceRole::Master;
            } else if device.hardware_locked {
                device.role = SubDeviceRole::FollowerHardwareLocked;
            } else {
                device.role = SubDeviceRole::FollowerDriftComp;
            }

            let enabled = device.role == SubDeviceRole::FollowerDriftComp
                && self.config.algorithm != DriftCompAlgorithm::None;
            let drift_ppm = ((device.measured_sample_rate_hz - nominal) / nominal) * 1_000_000.0;
            let ratio = if enabled {
                compute_resample_ratio(drift_ppm)
            } else {
                1.0
            };

            let state = self
                .drift_states
                .entry(id.clone())
                .or_insert_with(|| DriftCompState {
                    sub_device_id: id.clone(),
                    enabled,
                    measured_drift_ppm: drift_ppm,
                    smoothed_ratio: ratio,
                    accumulated_drift_frames: 0.0,
                    compensation_latency_frames: if enabled { latency } else { 0 },
                    locked: true,
                    stall_events: 0,
                });

            state.enabled = enabled;
            state.compensation_latency_frames = if enabled { latency } else { 0 };
            if !enabled {
                state.smoothed_ratio = 1.0;
                state.locked = true;
            }
        }
    }

    pub fn total_compensated_devices(&self) -> usize {
        self.drift_states.values().filter(|s| s.enabled).count()
    }

    pub fn audit(&self) -> DriftAuditReport {
        let total_sub_devices = self.sub_devices.len();
        let mut online_sub_devices = 0usize;
        let mut compensated_devices = 0usize;
        let mut hardware_locked_devices = 0usize;
        let mut max_abs_drift_ppm = 0.0_f64;
        let mut max_jitter_ppm = 0.0_f64;
        let mut total_compensation_latency_frames = 0u32;
        let mut warnings = Vec::new();
        let mut requires_master_failover = false;

        for (id, device) in &self.sub_devices {
            if device.online {
                online_sub_devices += 1;
            }
            if device.jitter_ppm > max_jitter_ppm {
                max_jitter_ppm = device.jitter_ppm;
            }
            if device.role == SubDeviceRole::FollowerHardwareLocked {
                hardware_locked_devices += 1;
            }
            if id == &self.master_device_id {
                if !device.online {
                    requires_master_failover = true;
                    warnings.push(format!("主时钟设备 {id} 已离线，需要立即切换主时钟"));
                } else if device.jitter_ppm > self.config.max_master_jitter_ppm {
                    requires_master_failover = true;
                    warnings.push(format!(
                        "主时钟设备 {id} 抖动 ({:.2} ppm) 超过阈值 ({:.2} ppm)",
                        device.jitter_ppm, self.config.max_master_jitter_ppm
                    ));
                }
            }
        }

        for state in self.drift_states.values() {
            if state.enabled {
                compensated_devices += 1;
                total_compensation_latency_frames = total_compensation_latency_frames
                    .saturating_add(state.compensation_latency_frames);
            }
            let abs_drift = state.measured_drift_ppm.abs();
            if abs_drift > max_abs_drift_ppm {
                max_abs_drift_ppm = abs_drift;
            }
            if state.stall_events > 0 {
                warnings.push(format!(
                    "子设备 {} 发生 {} 次漂移补偿失锁事件",
                    state.sub_device_id, state.stall_events
                ));
            }
        }

        DriftAuditReport {
            total_sub_devices,
            online_sub_devices,
            compensated_devices,
            hardware_locked_devices,
            max_abs_drift_ppm,
            max_jitter_ppm,
            total_compensation_latency_frames,
            requires_master_failover,
            warnings,
        }
    }

    pub fn snapshot(&self) -> AggregateTopologySnapshot {
        let locked_device_ids = self
            .drift_states
            .iter()
            .filter(|(_, state)| state.locked)
            .map(|(id, _)| id.clone())
            .collect();

        AggregateTopologySnapshot {
            aggregate_id: self.aggregate_id.clone(),
            nominal_sample_rate_hz: self.nominal_sample_rate_hz,
            master_device_id: self.master_device_id.clone(),
            active_sub_devices: self.sub_devices.clone(),
            drift_states: self.drift_states.clone(),
            switch_history: self.switch_history.clone(),
            next_sequence: self.next_sequence,
            locked_device_ids,
        }
    }
}

fn pick_best_master(
    sub_devices: &BTreeMap<String, AggregateSubDevice>,
    target_rate_hz: u32,
    config: &DriftCompConfig,
    exclude_id: Option<&str>,
) -> Result<String, AggregateDriftError> {
    if let Some(preferred_id) = &config.preferred_master_id
        && exclude_id != Some(preferred_id.as_str())
        && let Some(device) = sub_devices.get(preferred_id)
        && device.is_master_eligible(target_rate_hz, config.max_master_jitter_ppm)
    {
        return Ok(preferred_id.clone());
    }

    let mut best_id: Option<String> = None;
    let mut best_score: Option<(u8, u8, i64, String)> = None;

    for (id, device) in sub_devices {
        if exclude_id == Some(id.as_str()) {
            continue;
        }
        if !device.is_master_eligible(target_rate_hz, config.max_master_jitter_ppm) {
            continue;
        }
        let jitter_penalty = (device.jitter_ppm * 1000.0).round() as i64;
        let candidate = (
            device.clock_priority,
            device.clock_domain.rank(),
            -jitter_penalty,
            id.clone(),
        );
        if let Some(ref current_best) = best_score {
            if candidate > *current_best {
                best_score = Some(candidate);
                best_id = Some(id.clone());
            }
        } else {
            best_score = Some(candidate);
            best_id = Some(id.clone());
        }
    }

    best_id.ok_or(AggregateDriftError::NoEligibleMaster)
}

#[cfg(test)]
mod tests;
