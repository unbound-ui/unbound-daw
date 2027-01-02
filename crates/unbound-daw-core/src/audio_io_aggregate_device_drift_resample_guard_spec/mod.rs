use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const NANOS_PER_SECOND: f64 = 1_000_000_000.0;
const PPM_SCALE: f64 = 1_000_000.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 16;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const MAX_EVENT_HISTORY: usize = 512;
const DEFAULT_MAX_DEVICES: usize = 16;
const DEFAULT_MAX_PPM_CORRECTION: f64 = 500.0;
const DEFAULT_DEADBAND_PPM: f64 = 2.0;
const DEFAULT_WARNING_PPM: f64 = 100.0;
const DEFAULT_CRITICAL_PPM: f64 = 300.0;
const DEFAULT_SLIP_THRESHOLD_FRAMES: f64 = 64.0;
const DEFAULT_SLEW_RATE_PPM_PER_SEC: f64 = 50.0;
const DEFAULT_KP: f64 = 0.45;
const DEFAULT_KI: f64 = 0.08;
const DEFAULT_KD: f64 = 0.05;
const DEFAULT_INTEGRAL_CLAMP_PPM: f64 = 250.0;
const DEFAULT_WINDOW_CAPACITY: usize = 16;
const DEFAULT_MIN_SAMPLES_FOR_LOCK: usize = 4;
const DEFAULT_CONSECUTIVE_SLIPS_TO_QUARANTINE: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriftGuardError {
    InvalidSampleRate {
        device_id: String,
        rate_hz: u32,
    },
    InvalidBufferSize {
        device_id: String,
        frames: u32,
    },
    InvalidPolicy {
        reason: String,
    },
    DuplicateDevice {
        device_id: String,
    },
    UnknownDevice {
        device_id: String,
    },
    EmptyTopology,
    MissingMasterDevice {
        master_id: String,
    },
    NonMonotonicTimestamp {
        device_id: String,
        prev_ns: u64,
        next_ns: u64,
    },
    InvalidObservation {
        device_id: String,
        detail: String,
    },
    LimitExceeded {
        resource: String,
        current: usize,
        max: usize,
    },
}

impl fmt::Display for DriftGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { device_id, rate_hz } => {
                write!(f, "设备 {device_id} 的采样率 {rate_hz} Hz 超出有效范围")
            }
            Self::InvalidBufferSize { device_id, frames } => {
                write!(f, "设备 {device_id} 的缓冲区帧数 {frames} 超出有效范围")
            }
            Self::InvalidPolicy { reason } => write!(f, "保护策略配置无效：{reason}"),
            Self::DuplicateDevice { device_id } => write!(f, "聚合设备重复注册：{device_id}"),
            Self::UnknownDevice { device_id } => write!(f, "未找到已注册设备：{device_id}"),
            Self::EmptyTopology => write!(f, "聚合设备拓扑为空，无法执行快照汇总"),
            Self::MissingMasterDevice { master_id } => {
                write!(f, "缺少主时钟设备：{master_id}")
            }
            Self::NonMonotonicTimestamp {
                device_id,
                prev_ns,
                next_ns,
            } => write!(
                f,
                "设备 {device_id} 的时间戳未单调递增：前值 {prev_ns} ns，新值 {next_ns} ns"
            ),
            Self::InvalidObservation { device_id, detail } => {
                write!(f, "设备 {device_id} 的时钟观测数据无效：{detail}")
            }
            Self::LimitExceeded {
                resource,
                current,
                max,
            } => write!(f, "资源 {resource} 超出上限：当前 {current}，上限 {max}"),
        }
    }
}

impl std::error::Error for DriftGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceRole {
    Master,
    Follower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSourceKind {
    HardwareWordClock,
    PtpNetwork,
    InternalCrystal,
    UsbIsochronous,
    VirtualLoopback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleQuality {
    LinearFast,
    CubicHermite,
    WindowedSinc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardMode {
    MonitorOnly,
    AdaptiveServo,
    FreezeRatio,
    FailSafeBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftHealthState {
    Locked,
    Tracking,
    Drifting,
    Saturated,
    SlipDetected,
    Quarantined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftActionKind {
    HoldNominal,
    AdjustRatio,
    InsertSilenceFrames,
    DropExcessFrames,
    ResetServo,
    QuarantineDevice,
    PromoteBackupMaster,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceSpec {
    pub device_id: String,
    pub display_name: String,
    pub role: DeviceRole,
    pub clock_source: ClockSourceKind,
    pub nominal_rate_hz: u32,
    pub buffer_frames: u32,
    pub priority: u32,
    pub resampler_quality: ResampleQuality,
}

impl DeviceSpec {
    pub fn validate(&self) -> Result<(), DriftGuardError> {
        if self.device_id.trim().is_empty() {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "设备标识不能为空".to_string(),
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.nominal_rate_hz) {
            return Err(DriftGuardError::InvalidSampleRate {
                device_id: self.device_id.clone(),
                rate_hz: self.nominal_rate_hz,
            });
        }
        if !(MIN_BUFFER_FRAMES..=MAX_BUFFER_FRAMES).contains(&self.buffer_frames) {
            return Err(DriftGuardError::InvalidBufferSize {
                device_id: self.device_id.clone(),
                frames: self.buffer_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardPolicy {
    pub max_devices: usize,
    pub max_ppm_correction: f64,
    pub deadband_ppm: f64,
    pub warning_ppm: f64,
    pub critical_ppm: f64,
    pub slip_threshold_frames: f64,
    pub slew_rate_ppm_per_sec: f64,
    pub kp: f64,
    pub ki: f64,
    pub kd: f64,
    pub integral_clamp_ppm: f64,
    pub window_capacity: usize,
    pub min_samples_for_lock: usize,
    pub consecutive_slips_to_quarantine: u32,
    pub mode: GuardMode,
}

impl Default for GuardPolicy {
    fn default() -> Self {
        Self {
            max_devices: DEFAULT_MAX_DEVICES,
            max_ppm_correction: DEFAULT_MAX_PPM_CORRECTION,
            deadband_ppm: DEFAULT_DEADBAND_PPM,
            warning_ppm: DEFAULT_WARNING_PPM,
            critical_ppm: DEFAULT_CRITICAL_PPM,
            slip_threshold_frames: DEFAULT_SLIP_THRESHOLD_FRAMES,
            slew_rate_ppm_per_sec: DEFAULT_SLEW_RATE_PPM_PER_SEC,
            kp: DEFAULT_KP,
            ki: DEFAULT_KI,
            kd: DEFAULT_KD,
            integral_clamp_ppm: DEFAULT_INTEGRAL_CLAMP_PPM,
            window_capacity: DEFAULT_WINDOW_CAPACITY,
            min_samples_for_lock: DEFAULT_MIN_SAMPLES_FOR_LOCK,
            consecutive_slips_to_quarantine: DEFAULT_CONSECUTIVE_SLIPS_TO_QUARANTINE,
            mode: GuardMode::AdaptiveServo,
        }
    }
}

impl GuardPolicy {
    pub fn validate(&self) -> Result<(), DriftGuardError> {
        if self.max_devices == 0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "最大设备数量必须大于 0".to_string(),
            });
        }
        if !self.max_ppm_correction.is_finite() || self.max_ppm_correction <= 0.0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "最大 ppm 修正量必须为有限正数".to_string(),
            });
        }
        if !self.deadband_ppm.is_finite() || self.deadband_ppm < 0.0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "死区阈值必须为有限非负数".to_string(),
            });
        }
        if !self.warning_ppm.is_finite() || self.warning_ppm <= self.deadband_ppm {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "告警 ppm 阈值必须大于死区阈值".to_string(),
            });
        }
        if !self.critical_ppm.is_finite()
            || self.critical_ppm < self.warning_ppm
            || self.critical_ppm > self.max_ppm_correction
        {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "严重 ppm 阈值必须位于告警阈值与最大修正量之间".to_string(),
            });
        }
        if !self.slip_threshold_frames.is_finite() || self.slip_threshold_frames <= 0.0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "滑帧判定阈值必须为有限正数".to_string(),
            });
        }
        if !self.slew_rate_ppm_per_sec.is_finite() || self.slew_rate_ppm_per_sec <= 0.0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "斜率限制必须为有限正数".to_string(),
            });
        }
        if !self.kp.is_finite()
            || self.kp < 0.0
            || !self.ki.is_finite()
            || self.ki < 0.0
            || !self.kd.is_finite()
            || self.kd < 0.0
        {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "伺服控制增益必须为有限非负数".to_string(),
            });
        }
        if !self.integral_clamp_ppm.is_finite() || self.integral_clamp_ppm < 0.0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "积分限幅必须为有限非负数".to_string(),
            });
        }
        if self.window_capacity < 2 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "平滑窗口容量必须至少为 2".to_string(),
            });
        }
        if self.min_samples_for_lock < 2 || self.min_samples_for_lock > self.window_capacity {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "锁定最小样本数必须位于 2 与窗口容量之间".to_string(),
            });
        }
        if self.consecutive_slips_to_quarantine == 0 {
            return Err(DriftGuardError::InvalidPolicy {
                reason: "隔离触发连续滑帧次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockObservation {
    pub device_id: String,
    pub timestamp_ns: u64,
    pub cumulative_frames: u64,
    pub buffer_fill_frames: u32,
    pub xrun_detected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftWindowSample {
    pub timestamp_ns: u64,
    pub measured_ppm: f64,
    pub phase_error_frames: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceServoState {
    pub spec: DeviceSpec,
    pub health: DriftHealthState,
    pub last_timestamp_ns: Option<u64>,
    pub last_cumulative_frames: u64,
    pub current_ratio: f64,
    pub target_ratio: f64,
    pub applied_ppm: f64,
    pub measured_ppm: f64,
    pub smoothed_ppm: f64,
    pub phase_error_frames: f64,
    pub integral_ppm: f64,
    pub prev_error_ppm: f64,
    pub consecutive_slips: u32,
    pub total_slips: u64,
    pub total_inserted_frames: u64,
    pub total_dropped_frames: u64,
    pub samples: Vec<DriftWindowSample>,
    pub locked_at_ns: Option<u64>,
    pub quarantined_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardDecision {
    pub device_id: String,
    pub timestamp_ns: u64,
    pub health: DriftHealthState,
    pub action: DriftActionKind,
    pub measured_ppm: f64,
    pub smoothed_ppm: f64,
    pub applied_ppm: f64,
    pub resample_ratio: f64,
    pub phase_error_frames: f64,
    pub correction_frames: i64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceHealthSummary {
    pub device_id: String,
    pub role: DeviceRole,
    pub health: DriftHealthState,
    pub current_ratio: f64,
    pub applied_ppm: f64,
    pub smoothed_ppm: f64,
    pub phase_error_frames: f64,
    pub total_slips: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateClockSnapshot {
    pub master_id: String,
    pub total_devices: usize,
    pub locked_count: usize,
    pub tracking_count: usize,
    pub drifting_count: usize,
    pub saturated_count: usize,
    pub slip_count: usize,
    pub quarantined_count: usize,
    pub max_abs_ppm: f64,
    pub devices: BTreeMap<String, DeviceHealthSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftEventRecord {
    pub seq: u64,
    pub timestamp_ns: u64,
    pub device_id: String,
    pub previous_health: DriftHealthState,
    pub new_health: DriftHealthState,
    pub action: DriftActionKind,
    pub reason: String,
}

pub fn ppm_to_resample_ratio(ppm: f64) -> f64 {
    if !ppm.is_finite() {
        return 1.0;
    }
    let ratio = 1.0 + ppm / PPM_SCALE;
    if !ratio.is_finite() || ratio <= 0.0 {
        1.0
    } else {
        ratio
    }
}

pub fn resample_ratio_to_ppm(ratio: f64) -> f64 {
    if !ratio.is_finite() || ratio <= 0.0 {
        return 0.0;
    }
    (ratio - 1.0) * PPM_SCALE
}

pub fn compute_nominal_frames(elapsed_ns: u64, sample_rate_hz: u32) -> f64 {
    (elapsed_ns as f64) * (sample_rate_hz as f64) / NANOS_PER_SECOND
}

pub fn compute_measured_ppm(observed_frames: f64, expected_frames: f64) -> f64 {
    if !observed_frames.is_finite() || !expected_frames.is_finite() || expected_frames <= 0.0 {
        return 0.0;
    }
    ((observed_frames - expected_frames) / expected_frames) * PPM_SCALE
}

pub fn apply_slew_limit(current_ppm: f64, target_ppm: f64, max_delta_ppm: f64) -> f64 {
    if !current_ppm.is_finite() || !target_ppm.is_finite() {
        return 0.0;
    }
    if !max_delta_ppm.is_finite() || max_delta_ppm <= 0.0 {
        return current_ppm;
    }
    let delta = target_ppm - current_ppm;
    if delta.abs() <= max_delta_ppm {
        target_ppm
    } else {
        current_ppm + delta.signum() * max_delta_ppm
    }
}

pub fn compute_median_ppm(samples: &[DriftWindowSample]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut values: Vec<f64> = samples
        .iter()
        .map(|s| s.measured_ppm)
        .filter(|v| v.is_finite())
        .collect();
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        (values[mid - 1] + values[mid]) * 0.5
    }
}

pub struct AggregateDriftResampleGuard {
    policy: GuardPolicy,
    devices: BTreeMap<String, DeviceServoState>,
    events: Vec<DriftEventRecord>,
    next_event_seq: u64,
}

impl AggregateDriftResampleGuard {
    pub fn new(policy: GuardPolicy) -> Result<Self, DriftGuardError> {
        policy.validate()?;
        Ok(Self {
            policy,
            devices: BTreeMap::new(),
            events: Vec::new(),
            next_event_seq: 1,
        })
    }

    pub fn policy(&self) -> &GuardPolicy {
        &self.policy
    }

    pub fn set_mode(&mut self, mode: GuardMode) {
        self.policy.mode = mode;
    }

    pub fn registered_device_ids(&self) -> BTreeSet<String> {
        self.devices.keys().cloned().collect()
    }

    pub fn device_state(&self, device_id: &str) -> Option<&DeviceServoState> {
        self.devices.get(device_id)
    }

    pub fn events(&self) -> &[DriftEventRecord] {
        &self.events
    }

    pub fn register_device(&mut self, spec: DeviceSpec) -> Result<(), DriftGuardError> {
        spec.validate()?;
        if self.devices.len() >= self.policy.max_devices {
            return Err(DriftGuardError::LimitExceeded {
                resource: "聚合设备数量".to_string(),
                current: self.devices.len(),
                max: self.policy.max_devices,
            });
        }
        if self.devices.contains_key(&spec.device_id) {
            return Err(DriftGuardError::DuplicateDevice {
                device_id: spec.device_id,
            });
        }
        if spec.role == DeviceRole::Master {
            for state in self.devices.values() {
                if state.spec.role == DeviceRole::Master {
                    return Err(DriftGuardError::InvalidPolicy {
                        reason: format!("已存在主时钟设备：{}", state.spec.device_id),
                    });
                }
            }
        }
        let id = spec.device_id.clone();
        let initial_health = if spec.role == DeviceRole::Master {
            DriftHealthState::Locked
        } else {
            DriftHealthState::Tracking
        };
        let state = DeviceServoState {
            spec,
            health: initial_health,
            last_timestamp_ns: None,
            last_cumulative_frames: 0,
            current_ratio: 1.0,
            target_ratio: 1.0,
            applied_ppm: 0.0,
            measured_ppm: 0.0,
            smoothed_ppm: 0.0,
            phase_error_frames: 0.0,
            integral_ppm: 0.0,
            prev_error_ppm: 0.0,
            consecutive_slips: 0,
            total_slips: 0,
            total_inserted_frames: 0,
            total_dropped_frames: 0,
            samples: Vec::new(),
            locked_at_ns: None,
            quarantined_reason: None,
        };
        self.devices.insert(id, state);
        Ok(())
    }

    pub fn unregister_device(&mut self, device_id: &str) -> Result<DeviceSpec, DriftGuardError> {
        let removed =
            self.devices
                .remove(device_id)
                .ok_or_else(|| DriftGuardError::UnknownDevice {
                    device_id: device_id.to_string(),
                })?;
        Ok(removed.spec)
    }

    pub fn promote_master(&mut self, new_master_id: &str) -> Result<(), DriftGuardError> {
        if !self.devices.contains_key(new_master_id) {
            return Err(DriftGuardError::UnknownDevice {
                device_id: new_master_id.to_string(),
            });
        }
        let mut previous_master_id = None;
        for (id, state) in &mut self.devices {
            if state.spec.role == DeviceRole::Master && id != new_master_id {
                state.spec.role = DeviceRole::Follower;
                previous_master_id = Some(id.clone());
            }
        }
        if let Some(target) = self.devices.get_mut(new_master_id) {
            let prev_health = target.health;
            target.spec.role = DeviceRole::Master;
            target.health = DriftHealthState::Locked;
            target.current_ratio = 1.0;
            target.target_ratio = 1.0;
            target.applied_ppm = 0.0;
            target.integral_ppm = 0.0;
            target.prev_error_ppm = 0.0;
            target.consecutive_slips = 0;
            target.quarantined_reason = None;
            let ts = target.last_timestamp_ns.unwrap_or(0);
            let reason = match previous_master_id {
                Some(old_id) => format!("主时钟已由 {old_id} 切换至 {new_master_id}"),
                None => format!("设备 {new_master_id} 已晋升为主时钟"),
            };
            self.record_event(
                ts,
                new_master_id.to_string(),
                prev_health,
                DriftHealthState::Locked,
                DriftActionKind::PromoteBackupMaster,
                reason,
            );
        }
        Ok(())
    }

    pub fn reset_device_servo(&mut self, device_id: &str) -> Result<(), DriftGuardError> {
        let state =
            self.devices
                .get_mut(device_id)
                .ok_or_else(|| DriftGuardError::UnknownDevice {
                    device_id: device_id.to_string(),
                })?;
        let prev_health = state.health;
        state.current_ratio = 1.0;
        state.target_ratio = 1.0;
        state.applied_ppm = 0.0;
        state.measured_ppm = 0.0;
        state.smoothed_ppm = 0.0;
        state.phase_error_frames = 0.0;
        state.integral_ppm = 0.0;
        state.prev_error_ppm = 0.0;
        state.consecutive_slips = 0;
        state.samples.clear();
        state.locked_at_ns = None;
        state.quarantined_reason = None;
        state.health = if state.spec.role == DeviceRole::Master {
            DriftHealthState::Locked
        } else {
            DriftHealthState::Tracking
        };
        let ts = state.last_timestamp_ns.unwrap_or(0);
        let new_health = state.health;
        self.record_event(
            ts,
            device_id.to_string(),
            prev_health,
            new_health,
            DriftActionKind::ResetServo,
            "伺服状态已重置并恢复标称重采样率".to_string(),
        );
        Ok(())
    }

    pub fn quarantine_device(
        &mut self,
        device_id: &str,
        reason: &str,
        timestamp_ns: u64,
    ) -> Result<GuardDecision, DriftGuardError> {
        let state =
            self.devices
                .get_mut(device_id)
                .ok_or_else(|| DriftGuardError::UnknownDevice {
                    device_id: device_id.to_string(),
                })?;
        let prev_health = state.health;
        state.health = DriftHealthState::Quarantined;
        state.current_ratio = 1.0;
        state.target_ratio = 1.0;
        state.applied_ppm = 0.0;
        state.quarantined_reason = Some(reason.to_string());
        let measured = state.measured_ppm;
        let smoothed = state.smoothed_ppm;
        let phase_err = state.phase_error_frames;
        self.record_event(
            timestamp_ns,
            device_id.to_string(),
            prev_health,
            DriftHealthState::Quarantined,
            DriftActionKind::QuarantineDevice,
            reason.to_string(),
        );
        Ok(GuardDecision {
            device_id: device_id.to_string(),
            timestamp_ns,
            health: DriftHealthState::Quarantined,
            action: DriftActionKind::QuarantineDevice,
            measured_ppm: measured,
            smoothed_ppm: smoothed,
            applied_ppm: 0.0,
            resample_ratio: 1.0,
            phase_error_frames: phase_err,
            correction_frames: 0,
            detail: format!("设备已隔离：{reason}"),
        })
    }

    pub fn ingest_observation(
        &mut self,
        obs: ClockObservation,
    ) -> Result<GuardDecision, DriftGuardError> {
        let policy = self.policy.clone();
        let state =
            self.devices
                .get_mut(&obs.device_id)
                .ok_or_else(|| DriftGuardError::UnknownDevice {
                    device_id: obs.device_id.clone(),
                })?;

        if obs.buffer_fill_frames > state.spec.buffer_frames.saturating_mul(4) {
            return Err(DriftGuardError::InvalidObservation {
                device_id: obs.device_id,
                detail: format!("缓冲填充帧数 {} 异常偏大", obs.buffer_fill_frames),
            });
        }

        if let Some(prev_ts) = state.last_timestamp_ns {
            if obs.timestamp_ns <= prev_ts {
                return Err(DriftGuardError::NonMonotonicTimestamp {
                    device_id: obs.device_id,
                    prev_ns: prev_ts,
                    next_ns: obs.timestamp_ns,
                });
            }
            if obs.cumulative_frames < state.last_cumulative_frames {
                return Err(DriftGuardError::InvalidObservation {
                    device_id: obs.device_id,
                    detail: format!(
                        "累计帧数倒退：前值 {}，新值 {}",
                        state.last_cumulative_frames, obs.cumulative_frames
                    ),
                });
            }
        } else {
            state.last_timestamp_ns = Some(obs.timestamp_ns);
            state.last_cumulative_frames = obs.cumulative_frames;
            let init_health = if state.spec.role == DeviceRole::Master {
                state.locked_at_ns = Some(obs.timestamp_ns);
                DriftHealthState::Locked
            } else {
                DriftHealthState::Tracking
            };
            state.health = init_health;
            return Ok(GuardDecision {
                device_id: obs.device_id,
                timestamp_ns: obs.timestamp_ns,
                health: init_health,
                action: DriftActionKind::HoldNominal,
                measured_ppm: 0.0,
                smoothed_ppm: 0.0,
                applied_ppm: 0.0,
                resample_ratio: 1.0,
                phase_error_frames: 0.0,
                correction_frames: 0,
                detail: "已建立首帧时钟基准".to_string(),
            });
        }

        if state.health == DriftHealthState::Quarantined {
            state.last_timestamp_ns = Some(obs.timestamp_ns);
            state.last_cumulative_frames = obs.cumulative_frames;
            return Ok(GuardDecision {
                device_id: obs.device_id,
                timestamp_ns: obs.timestamp_ns,
                health: DriftHealthState::Quarantined,
                action: DriftActionKind::QuarantineDevice,
                measured_ppm: state.measured_ppm,
                smoothed_ppm: state.smoothed_ppm,
                applied_ppm: 0.0,
                resample_ratio: 1.0,
                phase_error_frames: state.phase_error_frames,
                correction_frames: 0,
                detail: "设备处于隔离状态，保持静音直通".to_string(),
            });
        }

        let prev_ts = state.last_timestamp_ns.unwrap_or(obs.timestamp_ns);
        let elapsed_ns = obs.timestamp_ns.saturating_sub(prev_ts);
        let dt_sec = (elapsed_ns as f64) / NANOS_PER_SECOND;
        let observed_delta = obs
            .cumulative_frames
            .saturating_sub(state.last_cumulative_frames) as f64;
        let expected_delta = compute_nominal_frames(elapsed_ns, state.spec.nominal_rate_hz);
        let measured_ppm = compute_measured_ppm(observed_delta, expected_delta);
        let phase_error = observed_delta - expected_delta;

        state.last_timestamp_ns = Some(obs.timestamp_ns);
        state.last_cumulative_frames = obs.cumulative_frames;
        state.measured_ppm = measured_ppm;
        state.phase_error_frames = phase_error;

        state.samples.push(DriftWindowSample {
            timestamp_ns: obs.timestamp_ns,
            measured_ppm,
            phase_error_frames: phase_error,
        });
        while state.samples.len() > policy.window_capacity {
            state.samples.remove(0);
        }
        let smoothed_ppm = compute_median_ppm(&state.samples);
        state.smoothed_ppm = smoothed_ppm;

        let prev_health = state.health;

        if state.spec.role == DeviceRole::Master {
            state.health = DriftHealthState::Locked;
            state.current_ratio = 1.0;
            state.target_ratio = 1.0;
            state.applied_ppm = 0.0;
            if state.locked_at_ns.is_none() {
                state.locked_at_ns = Some(obs.timestamp_ns);
            }
            return Ok(GuardDecision {
                device_id: obs.device_id,
                timestamp_ns: obs.timestamp_ns,
                health: DriftHealthState::Locked,
                action: DriftActionKind::HoldNominal,
                measured_ppm,
                smoothed_ppm,
                applied_ppm: 0.0,
                resample_ratio: 1.0,
                phase_error_frames: phase_error,
                correction_frames: 0,
                detail: "主时钟设备维持标称采样率锁定".to_string(),
            });
        }

        let slip_hit = obs.xrun_detected || phase_error.abs() >= policy.slip_threshold_frames;
        if slip_hit {
            state.consecutive_slips = state.consecutive_slips.saturating_add(1);
            state.total_slips = state.total_slips.saturating_add(1);
            let corr = phase_error.round() as i64;
            let action = if state.consecutive_slips >= policy.consecutive_slips_to_quarantine {
                state.health = DriftHealthState::Quarantined;
                state.current_ratio = 1.0;
                state.target_ratio = 1.0;
                state.applied_ppm = 0.0;
                state.quarantined_reason = Some(format!(
                    "连续滑帧达到 {} 次，已自动隔离",
                    state.consecutive_slips
                ));
                DriftActionKind::QuarantineDevice
            } else if corr < 0 {
                let insert_n = corr.unsigned_abs();
                state.total_inserted_frames = state.total_inserted_frames.saturating_add(insert_n);
                state.health = DriftHealthState::SlipDetected;
                DriftActionKind::InsertSilenceFrames
            } else {
                let drop_n = corr.unsigned_abs();
                state.total_dropped_frames = state.total_dropped_frames.saturating_add(drop_n);
                state.health = DriftHealthState::SlipDetected;
                DriftActionKind::DropExcessFrames
            };
            let new_health = state.health;
            let detail = match action {
                DriftActionKind::QuarantineDevice => "连续滑帧超限，自动隔离从设备".to_string(),
                DriftActionKind::InsertSilenceFrames => "检测到欠载滑帧，执行静音补帧".to_string(),
                DriftActionKind::DropExcessFrames => "检测到过载滑帧，执行超额丢帧".to_string(),
                _ => "检测到时钟滑帧".to_string(),
            };
            let applied = state.applied_ppm;
            let ratio = state.current_ratio;
            let correction_frames = if action == DriftActionKind::QuarantineDevice {
                0
            } else {
                -corr
            };
            self.record_event(
                obs.timestamp_ns,
                obs.device_id.clone(),
                prev_health,
                new_health,
                action,
                detail.clone(),
            );
            return Ok(GuardDecision {
                device_id: obs.device_id,
                timestamp_ns: obs.timestamp_ns,
                health: new_health,
                action,
                measured_ppm,
                smoothed_ppm,
                applied_ppm: applied,
                resample_ratio: ratio,
                phase_error_frames: phase_error,
                correction_frames,
                detail,
            });
        }

        state.consecutive_slips = 0;

        let (action, target_ppm, new_health, detail) = match policy.mode {
            GuardMode::MonitorOnly => {
                let health =
                    classify_drift_health(smoothed_ppm.abs(), state.samples.len(), &policy, false);
                (
                    DriftActionKind::HoldNominal,
                    0.0,
                    health,
                    "仅监控模式：记录漂移但保持标称比率".to_string(),
                )
            }
            GuardMode::FreezeRatio => {
                let health =
                    classify_drift_health(smoothed_ppm.abs(), state.samples.len(), &policy, false);
                (
                    DriftActionKind::HoldNominal,
                    state.applied_ppm,
                    health,
                    "冻结模式：保持当前重采样比率不变".to_string(),
                )
            }
            GuardMode::FailSafeBypass => (
                DriftActionKind::HoldNominal,
                0.0,
                DriftHealthState::Tracking,
                "安全旁路模式：恢复标称比率输出".to_string(),
            ),
            GuardMode::AdaptiveServo => {
                if smoothed_ppm.abs() <= policy.deadband_ppm {
                    let health = if state.samples.len() >= policy.min_samples_for_lock {
                        DriftHealthState::Locked
                    } else {
                        DriftHealthState::Tracking
                    };
                    (
                        DriftActionKind::HoldNominal,
                        state.applied_ppm,
                        health,
                        "漂移位于死区内，维持当前重采样比率".to_string(),
                    )
                } else {
                    let error = -smoothed_ppm;
                    let next_integral = (state.integral_ppm + error * dt_sec)
                        .clamp(-policy.integral_clamp_ppm, policy.integral_clamp_ppm);
                    let derivative = if dt_sec > 0.0 {
                        (error - state.prev_error_ppm) / dt_sec
                    } else {
                        0.0
                    };
                    state.integral_ppm = next_integral;
                    state.prev_error_ppm = error;
                    let raw_pid =
                        policy.kp * error + policy.ki * next_integral + policy.kd * derivative;
                    let max_delta = policy.slew_rate_ppm_per_sec * dt_sec;
                    let slewed = apply_slew_limit(state.applied_ppm, raw_pid, max_delta);
                    let clamped =
                        slewed.clamp(-policy.max_ppm_correction, policy.max_ppm_correction);
                    let saturated = (slewed - clamped).abs() > 1e-9
                        || smoothed_ppm.abs() >= policy.critical_ppm;
                    let health = classify_drift_health(
                        smoothed_ppm.abs(),
                        state.samples.len(),
                        &policy,
                        saturated,
                    );
                    let msg = if saturated {
                        "漂移修正已达限幅饱和区间".to_string()
                    } else {
                        "自适应伺服已更新重采样补偿比率".to_string()
                    };
                    (DriftActionKind::AdjustRatio, clamped, health, msg)
                }
            }
        };

        state.applied_ppm = target_ppm;
        state.target_ratio = ppm_to_resample_ratio(target_ppm);
        state.current_ratio = state.target_ratio;
        state.health = new_health;
        if new_health == DriftHealthState::Locked && state.locked_at_ns.is_none() {
            state.locked_at_ns = Some(obs.timestamp_ns);
        }
        let applied_ratio = state.current_ratio;

        if prev_health != new_health {
            self.record_event(
                obs.timestamp_ns,
                obs.device_id.clone(),
                prev_health,
                new_health,
                action,
                detail.clone(),
            );
        }

        Ok(GuardDecision {
            device_id: obs.device_id,
            timestamp_ns: obs.timestamp_ns,
            health: new_health,
            action,
            measured_ppm,
            smoothed_ppm,
            applied_ppm: target_ppm,
            resample_ratio: applied_ratio,
            phase_error_frames: phase_error,
            correction_frames: 0,
            detail,
        })
    }

    pub fn snapshot(&self) -> Result<AggregateClockSnapshot, DriftGuardError> {
        if self.devices.is_empty() {
            return Err(DriftGuardError::EmptyTopology);
        }
        let mut master_id = None;
        let mut locked_count = 0usize;
        let mut tracking_count = 0usize;
        let mut drifting_count = 0usize;
        let mut saturated_count = 0usize;
        let mut slip_count = 0usize;
        let mut quarantined_count = 0usize;
        let mut max_abs_ppm = 0.0_f64;
        let mut summaries = BTreeMap::new();

        for (id, state) in &self.devices {
            if state.spec.role == DeviceRole::Master {
                master_id = Some(id.clone());
            }
            match state.health {
                DriftHealthState::Locked => locked_count += 1,
                DriftHealthState::Tracking => tracking_count += 1,
                DriftHealthState::Drifting => drifting_count += 1,
                DriftHealthState::Saturated => saturated_count += 1,
                DriftHealthState::SlipDetected => slip_count += 1,
                DriftHealthState::Quarantined => quarantined_count += 1,
            }
            let abs_ppm = state.smoothed_ppm.abs();
            if abs_ppm > max_abs_ppm {
                max_abs_ppm = abs_ppm;
            }
            summaries.insert(
                id.clone(),
                DeviceHealthSummary {
                    device_id: id.clone(),
                    role: state.spec.role,
                    health: state.health,
                    current_ratio: state.current_ratio,
                    applied_ppm: state.applied_ppm,
                    smoothed_ppm: state.smoothed_ppm,
                    phase_error_frames: state.phase_error_frames,
                    total_slips: state.total_slips,
                },
            );
        }

        let resolved_master = master_id.ok_or_else(|| DriftGuardError::MissingMasterDevice {
            master_id: "未指定主时钟".to_string(),
        })?;

        Ok(AggregateClockSnapshot {
            master_id: resolved_master,
            total_devices: self.devices.len(),
            locked_count,
            tracking_count,
            drifting_count,
            saturated_count,
            slip_count,
            quarantined_count,
            max_abs_ppm,
            devices: summaries,
        })
    }

    fn record_event(
        &mut self,
        timestamp_ns: u64,
        device_id: String,
        previous_health: DriftHealthState,
        new_health: DriftHealthState,
        action: DriftActionKind,
        reason: String,
    ) {
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.events.push(DriftEventRecord {
            seq,
            timestamp_ns,
            device_id,
            previous_health,
            new_health,
            action,
            reason,
        });
        while self.events.len() > MAX_EVENT_HISTORY {
            self.events.remove(0);
        }
    }
}

fn classify_drift_health(
    abs_ppm: f64,
    sample_count: usize,
    policy: &GuardPolicy,
    saturated: bool,
) -> DriftHealthState {
    if saturated {
        DriftHealthState::Saturated
    } else if abs_ppm >= policy.warning_ppm {
        DriftHealthState::Drifting
    } else if abs_ppm <= policy.deadband_ppm && sample_count >= policy.min_samples_for_lock {
        DriftHealthState::Locked
    } else {
        DriftHealthState::Tracking
    }
}

#[cfg(test)]
mod tests;
