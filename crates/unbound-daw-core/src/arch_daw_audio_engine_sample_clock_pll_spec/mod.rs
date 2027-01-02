use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum SampleClockPllError {
    InvalidNominalSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidRingCapacity { capacity: u32, buffer_frames: u32 },
    InvalidTargetFillFrames { target: u32, capacity: u32 },
    InvalidGains,
    InvalidSmoothingAlpha(f64),
    InvalidMaxDriftPpm(f64),
    InvalidLockThreshold,
    InvalidDeviceId,
    InvalidSampleObservation,
    NonMonotonicTimestamp { previous_ns: u64, current_ns: u64 },
    UnknownDevice(String),
    DuplicateDevice(String),
    BufferOverrun { observed: u32, capacity: u32 },
}

impl fmt::Display for SampleClockPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNominalSampleRate(rate) => {
                write!(f, "标称采样率无效，必须大于 0，当前为 {}", rate)
            }
            Self::InvalidBufferFrames(frames) => {
                write!(f, "音频回调缓冲帧数无效，必须大于 0，当前为 {}", frames)
            }
            Self::InvalidRingCapacity {
                capacity,
                buffer_frames,
            } => {
                write!(
                    f,
                    "环形缓冲容量无效：容量 {} 不能小于单次缓冲帧数 {}",
                    capacity, buffer_frames
                )
            }
            Self::InvalidTargetFillFrames { target, capacity } => {
                write!(
                    f,
                    "目标填充帧数 {} 无效，必须大于 0 且小于容量 {}",
                    target, capacity
                )
            }
            Self::InvalidGains => {
                write!(
                    f,
                    "锁相环比例增益或积分增益无效，必须为有限非负数且不全为 0"
                )
            }
            Self::InvalidSmoothingAlpha(alpha) => {
                write!(f, "平滑系数 {} 无效，必须在 (0.0, 1.0] 范围内", alpha)
            }
            Self::InvalidMaxDriftPpm(ppm) => {
                write!(f, "最大允许滑移 {} ppm 无效，必须为有限正数", ppm)
            }
            Self::InvalidLockThreshold => {
                write!(f, "锁相阈值或连续锁定周期数配置无效")
            }
            Self::InvalidDeviceId => {
                write!(f, "时钟设备标识不能为空")
            }
            Self::InvalidSampleObservation => {
                write!(f, "时钟观测数据无效，包含非法帧数或非有限数值")
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                write!(
                    f,
                    "观测时间戳非单调递增：上一拍 {} ns，当前 {} ns",
                    previous_ns, current_ns
                )
            }
            Self::UnknownDevice(id) => {
                write!(f, "未注册的时钟设备标识：{}", id)
            }
            Self::DuplicateDevice(id) => {
                write!(f, "时钟设备标识已存在，禁止重复注册：{}", id)
            }
            Self::BufferOverrun { observed, capacity } => {
                write!(
                    f,
                    "观测缓冲填充帧数 {} 超出环形缓冲容量 {}",
                    observed, capacity
                )
            }
        }
    }
}

impl Error for SampleClockPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Fault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDomainRole {
    Master,
    Follower,
    Monitor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftSeverity {
    Nominal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BufferTrimAction {
    None,
    InsertFrames(u32),
    DropFrames(u32),
    ResampleAdjust { ratio: f64 },
    EmergencyReset { target_fill: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleClockPllConfig {
    pub nominal_sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub ring_capacity_frames: u32,
    pub target_fill_frames: u32,
    pub proportional_gain: f64,
    pub integral_gain: f64,
    pub smoothing_alpha: f64,
    pub max_drift_ppm: f64,
    pub lock_phase_error_frames: f64,
    pub lock_drift_ppm_threshold: f64,
    pub lock_consecutive_blocks: u32,
    pub unlock_phase_error_frames: f64,
    pub resync_phase_error_frames: f64,
    pub max_trim_frames_per_block: u32,
    pub trim_deadband_frames: f64,
    pub holdover_max_blocks: u32,
}

impl SampleClockPllConfig {
    pub fn default_48k_256() -> Self {
        Self::for_rate_and_buffer(48_000, 256)
    }

    pub fn for_rate_and_buffer(nominal_sample_rate_hz: u32, buffer_frames: u32) -> Self {
        let ring_capacity_frames = buffer_frames.saturating_mul(8);
        let target_fill_frames = buffer_frames.saturating_mul(4);
        Self {
            nominal_sample_rate_hz,
            buffer_frames,
            ring_capacity_frames,
            target_fill_frames,
            proportional_gain: 0.000_02,
            integral_gain: 0.000_002,
            smoothing_alpha: 0.25,
            max_drift_ppm: 500.0,
            lock_phase_error_frames: 8.0,
            lock_drift_ppm_threshold: 25.0,
            lock_consecutive_blocks: 4,
            unlock_phase_error_frames: 48.0,
            resync_phase_error_frames: buffer_frames.saturating_mul(2) as f64,
            max_trim_frames_per_block: 16,
            trim_deadband_frames: 4.0,
            holdover_max_blocks: 3,
        }
    }

    pub fn validate(&self) -> Result<(), SampleClockPllError> {
        if self.nominal_sample_rate_hz == 0 {
            return Err(SampleClockPllError::InvalidNominalSampleRate(
                self.nominal_sample_rate_hz,
            ));
        }
        if self.buffer_frames == 0 {
            return Err(SampleClockPllError::InvalidBufferFrames(self.buffer_frames));
        }
        if self.ring_capacity_frames < self.buffer_frames {
            return Err(SampleClockPllError::InvalidRingCapacity {
                capacity: self.ring_capacity_frames,
                buffer_frames: self.buffer_frames,
            });
        }
        if self.target_fill_frames == 0 || self.target_fill_frames >= self.ring_capacity_frames {
            return Err(SampleClockPllError::InvalidTargetFillFrames {
                target: self.target_fill_frames,
                capacity: self.ring_capacity_frames,
            });
        }
        if !self.proportional_gain.is_finite()
            || !self.integral_gain.is_finite()
            || self.proportional_gain < 0.0
            || self.integral_gain < 0.0
            || (self.proportional_gain == 0.0 && self.integral_gain == 0.0)
        {
            return Err(SampleClockPllError::InvalidGains);
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(SampleClockPllError::InvalidSmoothingAlpha(
                self.smoothing_alpha,
            ));
        }
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(SampleClockPllError::InvalidMaxDriftPpm(self.max_drift_ppm));
        }
        if !self.lock_phase_error_frames.is_finite()
            || self.lock_phase_error_frames <= 0.0
            || !self.lock_drift_ppm_threshold.is_finite()
            || self.lock_drift_ppm_threshold <= 0.0
            || self.lock_consecutive_blocks == 0
            || !self.unlock_phase_error_frames.is_finite()
            || self.unlock_phase_error_frames < self.lock_phase_error_frames
            || !self.resync_phase_error_frames.is_finite()
            || self.resync_phase_error_frames < self.unlock_phase_error_frames
            || !self.trim_deadband_frames.is_finite()
            || self.trim_deadband_frames < 0.0
        {
            return Err(SampleClockPllError::InvalidLockThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockObservation {
    pub device_id: String,
    pub timestamp_ns: u64,
    pub observed_frames: u64,
    pub buffer_fill_frames: u32,
    pub callback_jitter_ns: u64,
    pub dropout_detected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllTickReport {
    pub device_id: String,
    pub role: ClockDomainRole,
    pub state: PllLockState,
    pub phase_error_frames: f64,
    pub smoothed_phase_error_frames: f64,
    pub estimated_drift_ppm: f64,
    pub smoothed_drift_ppm: f64,
    pub resample_ratio: f64,
    pub trim_action: BufferTrimAction,
    pub severity: DriftSeverity,
    pub consecutive_locked_blocks: u32,
    pub resync_triggered: bool,
    pub accumulated_trimmed_frames: i64,
    pub estimated_fill_after_trim: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceClockSnapshot {
    pub device_id: String,
    pub role: ClockDomainRole,
    pub state: PllLockState,
    pub last_timestamp_ns: Option<u64>,
    pub latest_drift_ppm: f64,
    pub average_drift_ppm: f64,
    pub max_jitter_ns: u64,
    pub observation_count: u64,
    pub dropout_count: u64,
    pub resync_count: u64,
    pub inserted_frames_total: u64,
    pub dropped_frames_total: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleClockDiagnostics {
    pub total_devices: usize,
    pub locked_devices: usize,
    pub holdover_devices: usize,
    pub fault_devices: usize,
    pub max_abs_drift_ppm: f64,
    pub total_resync_count: u64,
    pub active_warning_devices: BTreeSet<String>,
    pub devices: BTreeMap<String, DeviceClockSnapshot>,
}

fn compute_buffer_trim(
    config: &SampleClockPllConfig,
    phase_error_frames: f64,
    drift_ppm: f64,
    resample_ratio: f64,
) -> BufferTrimAction {
    let abs_phase = phase_error_frames.abs();
    if abs_phase >= config.resync_phase_error_frames {
        return BufferTrimAction::EmergencyReset {
            target_fill: config.target_fill_frames,
        };
    }
    if abs_phase <= config.trim_deadband_frames {
        if drift_ppm.abs() > config.lock_drift_ppm_threshold * 0.5 {
            return BufferTrimAction::ResampleAdjust {
                ratio: resample_ratio,
            };
        }
        return BufferTrimAction::None;
    }
    let excess = (abs_phase - config.trim_deadband_frames).round() as u32;
    let step = excess.max(1).min(config.max_trim_frames_per_block);
    if phase_error_frames > 0.0 {
        BufferTrimAction::DropFrames(step)
    } else {
        BufferTrimAction::InsertFrames(step)
    }
}

#[derive(Debug, Clone)]
struct DevicePllState {
    role: ClockDomainRole,
    state: PllLockState,
    last_timestamp_ns: Option<u64>,
    smoothed_phase_error_frames: f64,
    smoothed_drift_ppm: f64,
    latest_drift_ppm: f64,
    drift_ppm_sum: f64,
    drift_sample_count: u64,
    integral_phase_error: f64,
    consecutive_locked_blocks: u32,
    holdover_blocks: u32,
    max_jitter_ns: u64,
    observation_count: u64,
    dropout_count: u64,
    resync_count: u64,
    inserted_frames_total: u64,
    dropped_frames_total: u64,
    accumulated_trimmed_frames: i64,
}

impl DevicePllState {
    fn new(role: ClockDomainRole) -> Self {
        Self {
            role,
            state: PllLockState::Unlocked,
            last_timestamp_ns: None,
            smoothed_phase_error_frames: 0.0,
            smoothed_drift_ppm: 0.0,
            latest_drift_ppm: 0.0,
            drift_ppm_sum: 0.0,
            drift_sample_count: 0,
            integral_phase_error: 0.0,
            consecutive_locked_blocks: 0,
            holdover_blocks: 0,
            max_jitter_ns: 0,
            observation_count: 0,
            dropout_count: 0,
            resync_count: 0,
            inserted_frames_total: 0,
            dropped_frames_total: 0,
            accumulated_trimmed_frames: 0,
        }
    }

    fn reset(&mut self) {
        let role = self.role;
        *self = Self::new(role);
    }

    fn snapshot(&self, device_id: &str) -> DeviceClockSnapshot {
        let average_drift_ppm = if self.drift_sample_count > 0 {
            self.drift_ppm_sum / (self.drift_sample_count as f64)
        } else {
            0.0
        };
        DeviceClockSnapshot {
            device_id: device_id.to_owned(),
            role: self.role,
            state: self.state,
            last_timestamp_ns: self.last_timestamp_ns,
            latest_drift_ppm: self.latest_drift_ppm,
            average_drift_ppm,
            max_jitter_ns: self.max_jitter_ns,
            observation_count: self.observation_count,
            dropout_count: self.dropout_count,
            resync_count: self.resync_count,
            inserted_frames_total: self.inserted_frames_total,
            dropped_frames_total: self.dropped_frames_total,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SampleClockPllController {
    config: SampleClockPllConfig,
    devices: BTreeMap<String, DevicePllState>,
}

impl SampleClockPllController {
    pub fn new(config: SampleClockPllConfig) -> Result<Self, SampleClockPllError> {
        config.validate()?;
        Ok(Self {
            config,
            devices: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &SampleClockPllConfig {
        &self.config
    }

    pub fn register_device(
        &mut self,
        device_id: &str,
        role: ClockDomainRole,
    ) -> Result<(), SampleClockPllError> {
        if device_id.trim().is_empty() {
            return Err(SampleClockPllError::InvalidDeviceId);
        }
        if self.devices.contains_key(device_id) {
            return Err(SampleClockPllError::DuplicateDevice(device_id.to_owned()));
        }
        self.devices
            .insert(device_id.to_owned(), DevicePllState::new(role));
        Ok(())
    }

    pub fn unregister_device(&mut self, device_id: &str) -> Result<(), SampleClockPllError> {
        if self.devices.remove(device_id).is_none() {
            return Err(SampleClockPllError::UnknownDevice(device_id.to_owned()));
        }
        Ok(())
    }

    pub fn has_device(&self, device_id: &str) -> bool {
        self.devices.contains_key(device_id)
    }

    pub fn device_ids(&self) -> Vec<String> {
        self.devices.keys().cloned().collect()
    }

    pub fn reset_device(&mut self, device_id: &str) -> Result<(), SampleClockPllError> {
        let dev = self
            .devices
            .get_mut(device_id)
            .ok_or_else(|| SampleClockPllError::UnknownDevice(device_id.to_owned()))?;
        dev.reset();
        Ok(())
    }

    pub fn enter_holdover(&mut self, device_id: &str) -> Result<PllLockState, SampleClockPllError> {
        let dev = self
            .devices
            .get_mut(device_id)
            .ok_or_else(|| SampleClockPllError::UnknownDevice(device_id.to_owned()))?;
        dev.state = PllLockState::Holdover;
        dev.consecutive_locked_blocks = 0;
        Ok(dev.state)
    }

    pub fn snapshot(&self, device_id: &str) -> Result<DeviceClockSnapshot, SampleClockPllError> {
        let dev = self
            .devices
            .get(device_id)
            .ok_or_else(|| SampleClockPllError::UnknownDevice(device_id.to_owned()))?;
        Ok(dev.snapshot(device_id))
    }

    pub fn diagnostics(&self) -> SampleClockDiagnostics {
        let mut locked_devices = 0usize;
        let mut holdover_devices = 0usize;
        let mut fault_devices = 0usize;
        let mut max_abs_drift_ppm = 0.0f64;
        let mut total_resync_count = 0u64;
        let mut active_warning_devices = BTreeSet::new();
        let mut devices = BTreeMap::new();

        for (id, dev) in &self.devices {
            match dev.state {
                PllLockState::Locked => locked_devices += 1,
                PllLockState::Holdover => holdover_devices += 1,
                PllLockState::Fault => fault_devices += 1,
                PllLockState::Unlocked | PllLockState::Acquiring => {}
            }
            let abs_drift = dev.smoothed_drift_ppm.abs();
            if abs_drift > max_abs_drift_ppm {
                max_abs_drift_ppm = abs_drift;
            }
            total_resync_count = total_resync_count.saturating_add(dev.resync_count);
            if abs_drift > self.config.lock_drift_ppm_threshold
                || matches!(dev.state, PllLockState::Holdover | PllLockState::Fault)
            {
                active_warning_devices.insert(id.clone());
            }
            devices.insert(id.clone(), dev.snapshot(id));
        }

        SampleClockDiagnostics {
            total_devices: self.devices.len(),
            locked_devices,
            holdover_devices,
            fault_devices,
            max_abs_drift_ppm,
            total_resync_count,
            active_warning_devices,
            devices,
        }
    }

    pub fn recommend_buffer_trim(
        &self,
        phase_error_frames: f64,
        drift_ppm: f64,
        resample_ratio: f64,
    ) -> BufferTrimAction {
        compute_buffer_trim(&self.config, phase_error_frames, drift_ppm, resample_ratio)
    }

    pub fn process_observation(
        &mut self,
        obs: &ClockObservation,
    ) -> Result<PllTickReport, SampleClockPllError> {
        if obs.device_id.trim().is_empty() {
            return Err(SampleClockPllError::InvalidDeviceId);
        }
        if obs.observed_frames == 0 {
            return Err(SampleClockPllError::InvalidSampleObservation);
        }
        if obs.buffer_fill_frames > self.config.ring_capacity_frames {
            return Err(SampleClockPllError::BufferOverrun {
                observed: obs.buffer_fill_frames,
                capacity: self.config.ring_capacity_frames,
            });
        }

        let cfg = &self.config;
        let dev = self
            .devices
            .get_mut(&obs.device_id)
            .ok_or_else(|| SampleClockPllError::UnknownDevice(obs.device_id.clone()))?;

        let raw_drift_ppm = if let Some(prev_ts) = dev.last_timestamp_ns {
            if obs.timestamp_ns <= prev_ts {
                return Err(SampleClockPllError::NonMonotonicTimestamp {
                    previous_ns: prev_ts,
                    current_ns: obs.timestamp_ns,
                });
            }
            let dt_ns = obs.timestamp_ns - prev_ts;
            let expected_frames =
                (dt_ns as f64) * (cfg.nominal_sample_rate_hz as f64) / 1_000_000_000.0;
            if !expected_frames.is_finite() || expected_frames <= 0.0 {
                return Err(SampleClockPllError::InvalidSampleObservation);
            }
            let ppm =
                ((obs.observed_frames as f64) - expected_frames) / expected_frames * 1_000_000.0;
            ppm.clamp(-cfg.max_drift_ppm, cfg.max_drift_ppm)
        } else {
            0.0
        };

        let is_first_obs = dev.last_timestamp_ns.is_none();
        dev.last_timestamp_ns = Some(obs.timestamp_ns);
        dev.observation_count = dev.observation_count.saturating_add(1);
        if obs.callback_jitter_ns > dev.max_jitter_ns {
            dev.max_jitter_ns = obs.callback_jitter_ns;
        }

        let phase_error_frames = (obs.buffer_fill_frames as f64) - (cfg.target_fill_frames as f64);
        let alpha = cfg.smoothing_alpha;

        if is_first_obs {
            dev.smoothed_phase_error_frames = phase_error_frames;
            dev.smoothed_drift_ppm = raw_drift_ppm;
            dev.latest_drift_ppm = raw_drift_ppm;
        } else {
            dev.smoothed_phase_error_frames =
                alpha * phase_error_frames + (1.0 - alpha) * dev.smoothed_phase_error_frames;
            dev.smoothed_drift_ppm = alpha * raw_drift_ppm + (1.0 - alpha) * dev.smoothed_drift_ppm;
            dev.latest_drift_ppm = raw_drift_ppm;
            dev.drift_ppm_sum += raw_drift_ppm;
            dev.drift_sample_count = dev.drift_sample_count.saturating_add(1);
        }

        let max_ratio_delta = cfg.max_drift_ppm * 1e-6;
        let max_integral = cfg.ring_capacity_frames as f64;
        dev.integral_phase_error =
            (dev.integral_phase_error + phase_error_frames).clamp(-max_integral, max_integral);

        let resample_ratio = if dev.role == ClockDomainRole::Master {
            1.0
        } else {
            let correction = cfg.proportional_gain * dev.smoothed_phase_error_frames
                + cfg.integral_gain * dev.integral_phase_error;
            (1.0 - correction).clamp(1.0 - max_ratio_delta, 1.0 + max_ratio_delta)
        };

        let mut trim_action = if dev.role == ClockDomainRole::Master {
            if phase_error_frames.abs() >= cfg.resync_phase_error_frames {
                BufferTrimAction::EmergencyReset {
                    target_fill: cfg.target_fill_frames,
                }
            } else {
                BufferTrimAction::None
            }
        } else {
            compute_buffer_trim(
                cfg,
                phase_error_frames,
                dev.smoothed_drift_ppm,
                resample_ratio,
            )
        };

        let mut resync_triggered = false;
        let mut estimated_fill_after_trim = obs.buffer_fill_frames;

        if obs.dropout_detected {
            dev.dropout_count = dev.dropout_count.saturating_add(1);
            dev.consecutive_locked_blocks = 0;
            dev.holdover_blocks = dev.holdover_blocks.saturating_add(1);
            if phase_error_frames.abs() >= cfg.resync_phase_error_frames {
                trim_action = BufferTrimAction::EmergencyReset {
                    target_fill: cfg.target_fill_frames,
                };
            }
            if dev.holdover_blocks > cfg.holdover_max_blocks {
                dev.state = PllLockState::Fault;
            } else {
                dev.state = PllLockState::Holdover;
            }
        } else {
            match trim_action {
                BufferTrimAction::EmergencyReset { target_fill } => {
                    resync_triggered = true;
                    dev.resync_count = dev.resync_count.saturating_add(1);
                    dev.consecutive_locked_blocks = 0;
                    dev.integral_phase_error = 0.0;
                    dev.holdover_blocks = 0;
                    dev.state = PllLockState::Acquiring;
                    let delta = (target_fill as i64) - (obs.buffer_fill_frames as i64);
                    dev.accumulated_trimmed_frames =
                        dev.accumulated_trimmed_frames.saturating_add(delta);
                    estimated_fill_after_trim = target_fill;
                }
                BufferTrimAction::InsertFrames(n) => {
                    dev.inserted_frames_total = dev.inserted_frames_total.saturating_add(n as u64);
                    dev.accumulated_trimmed_frames =
                        dev.accumulated_trimmed_frames.saturating_add(n as i64);
                    estimated_fill_after_trim = obs
                        .buffer_fill_frames
                        .saturating_add(n)
                        .min(cfg.ring_capacity_frames);
                }
                BufferTrimAction::DropFrames(n) => {
                    dev.dropped_frames_total = dev.dropped_frames_total.saturating_add(n as u64);
                    dev.accumulated_trimmed_frames =
                        dev.accumulated_trimmed_frames.saturating_sub(n as i64);
                    estimated_fill_after_trim = obs.buffer_fill_frames.saturating_sub(n);
                }
                BufferTrimAction::ResampleAdjust { .. } | BufferTrimAction::None => {}
            }

            if !resync_triggered {
                let within_lock = phase_error_frames.abs() <= cfg.lock_phase_error_frames
                    && dev.smoothed_drift_ppm.abs() <= cfg.lock_drift_ppm_threshold;
                if within_lock {
                    dev.holdover_blocks = 0;
                    dev.consecutive_locked_blocks = dev.consecutive_locked_blocks.saturating_add(1);
                    if dev.consecutive_locked_blocks >= cfg.lock_consecutive_blocks {
                        dev.state = PllLockState::Locked;
                    } else {
                        dev.state = PllLockState::Acquiring;
                    }
                } else {
                    dev.consecutive_locked_blocks = 0;
                    if dev.state == PllLockState::Locked
                        && phase_error_frames.abs() <= cfg.unlock_phase_error_frames
                    {
                        dev.state = PllLockState::Acquiring;
                    } else if dev.state == PllLockState::Holdover {
                        dev.holdover_blocks = dev.holdover_blocks.saturating_add(1);
                        if dev.holdover_blocks > cfg.holdover_max_blocks {
                            dev.state = PllLockState::Fault;
                        }
                    } else {
                        dev.state = PllLockState::Acquiring;
                    }
                }
            }
        }

        let severity = if resync_triggered
            || dev.state == PllLockState::Fault
            || dev.smoothed_drift_ppm.abs() >= cfg.max_drift_ppm * 0.8
        {
            DriftSeverity::Critical
        } else if dev.smoothed_drift_ppm.abs() > cfg.lock_drift_ppm_threshold
            || dev.state == PllLockState::Holdover
            || phase_error_frames.abs() > cfg.unlock_phase_error_frames
        {
            DriftSeverity::Warning
        } else {
            DriftSeverity::Nominal
        };

        Ok(PllTickReport {
            device_id: obs.device_id.clone(),
            role: dev.role,
            state: dev.state,
            phase_error_frames,
            smoothed_phase_error_frames: dev.smoothed_phase_error_frames,
            estimated_drift_ppm: dev.latest_drift_ppm,
            smoothed_drift_ppm: dev.smoothed_drift_ppm,
            resample_ratio,
            trim_action,
            severity,
            consecutive_locked_blocks: dev.consecutive_locked_blocks,
            resync_triggered,
            accumulated_trimmed_frames: dev.accumulated_trimmed_frames,
            estimated_fill_after_trim,
        })
    }
}

#[cfg(test)]
mod tests;
