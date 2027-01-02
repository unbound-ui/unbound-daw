use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_LOCKED_PPM_LIMIT: f64 = 5.0;
const DEFAULT_SLEW_PPM_LIMIT: f64 = 45.0;
const DEFAULT_RESYNC_PPM_LIMIT: f64 = 250.0;
const DEFAULT_MAX_RATIO_DELTA: f64 = 0.005;
const DEFAULT_CROSSFADE_FRAMES_FAST: u32 = 128;
const DEFAULT_CROSSFADE_FRAMES_MEDIUM: u32 = 256;
const DEFAULT_CROSSFADE_FRAMES_SLOW: u32 = 512;
const DEFAULT_LATENCY_LINEAR_FRAMES: u32 = 16;
const DEFAULT_LATENCY_CUBIC_FRAMES: u32 = 64;
const DEFAULT_LATENCY_SINC_FRAMES: u32 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockDomainId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioDeviceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceKind {
    InternalCrystal,
    WordClock,
    AdatOptical,
    SpdifCoax,
    AesEbu,
    PtpNetwork,
    UsbIsochronous,
    BluetoothTransport,
    VirtualLoopback,
}

impl ClockSourceKind {
    pub fn stability_tier(self) -> ClockStabilityTier {
        match self {
            Self::WordClock | Self::PtpNetwork => ClockStabilityTier::MasterReference,
            Self::AesEbu | Self::AdatOptical | Self::SpdifCoax => {
                ClockStabilityTier::ProfessionalLocked
            }
            Self::InternalCrystal => ClockStabilityTier::StandardHardware,
            Self::UsbIsochronous | Self::BluetoothTransport => {
                ClockStabilityTier::ConsumerIsochronous
            }
            Self::VirtualLoopback => ClockStabilityTier::SoftwareVirtual,
        }
    }

    pub fn base_priority(self) -> i32 {
        match self {
            Self::WordClock => 950,
            Self::PtpNetwork => 920,
            Self::AesEbu => 860,
            Self::AdatOptical => 820,
            Self::SpdifCoax => 780,
            Self::InternalCrystal => 700,
            Self::UsbIsochronous => 480,
            Self::BluetoothTransport => 260,
            Self::VirtualLoopback => 120,
        }
    }

    pub fn is_virtual(self) -> bool {
        matches!(self, Self::VirtualLoopback)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockStabilityTier {
    SoftwareVirtual,
    ConsumerIsochronous,
    StandardHardware,
    ProfessionalLocked,
    MasterReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResamplerQualityTier {
    Off,
    LowLatencyLinear,
    BalancedCubic,
    HighPrecisionSinc,
}

impl ResamplerQualityTier {
    pub fn latency_frames(self) -> u32 {
        match self {
            Self::Off => 0,
            Self::LowLatencyLinear => DEFAULT_LATENCY_LINEAR_FRAMES,
            Self::BalancedCubic => DEFAULT_LATENCY_CUBIC_FRAMES,
            Self::HighPrecisionSinc => DEFAULT_LATENCY_SINC_FRAMES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CompensationMode {
    HardwareLocked,
    CoreAudioDriftCorrection,
    AdaptiveSrcWindowed,
    ManualResampleBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SyncHealthState {
    Locked,
    Drifting,
    Slewing,
    Resyncing,
    ClockLost,
    FallbackMaster,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceClockDescriptor {
    pub device_id: AudioDeviceId,
    pub label: String,
    pub domain_id: ClockDomainId,
    pub source_kind: ClockSourceKind,
    pub nominal_sample_rate_hz: f64,
    pub measured_sample_rate_hz: f64,
    pub supports_hw_drift_correction: bool,
    pub jitter_ppm: f64,
    pub thermal_drift_ppm_per_sec: f64,
    pub priority_weight: i32,
    pub online: bool,
    pub is_input: bool,
    pub is_output: bool,
}

impl DeviceClockDescriptor {
    pub fn validate(&self) -> Result<(), ClockDomainError> {
        if self.label.trim().is_empty() {
            return Err(ClockDomainError::InvalidDeviceLabel {
                device_id: self.device_id,
            });
        }
        if !self.nominal_sample_rate_hz.is_finite() || self.nominal_sample_rate_hz <= 0.0 {
            return Err(ClockDomainError::InvalidSampleRate {
                device_id: self.device_id,
                rate_hz: self.nominal_sample_rate_hz,
            });
        }
        if !self.measured_sample_rate_hz.is_finite() || self.measured_sample_rate_hz <= 0.0 {
            return Err(ClockDomainError::InvalidSampleRate {
                device_id: self.device_id,
                rate_hz: self.measured_sample_rate_hz,
            });
        }
        if !self.jitter_ppm.is_finite() || self.jitter_ppm < 0.0 {
            return Err(ClockDomainError::NonFiniteTelemetry {
                device_id: self.device_id,
                field_name: "抖动指标 jitter_ppm",
            });
        }
        if !self.thermal_drift_ppm_per_sec.is_finite() {
            return Err(ClockDomainError::NonFiniteTelemetry {
                device_id: self.device_id,
                field_name: "温漂速率 thermal_drift_ppm_per_sec",
            });
        }
        Ok(())
    }

    pub fn instantaneous_ppm_offset(&self) -> f64 {
        ((self.measured_sample_rate_hz - self.nominal_sample_rate_hz) / self.nominal_sample_rate_hz)
            * 1_000_000.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftTelemetrySample {
    pub monotonic_ts_ms: u64,
    pub device_id: AudioDeviceId,
    pub domain_id: ClockDomainId,
    pub nominal_sample_rate_hz: f64,
    pub measured_sample_rate_hz: f64,
    pub phase_error_frames: f64,
    pub buffer_fill_ratio: f64,
    pub underrun_count: u32,
    pub overrun_count: u32,
}

impl DriftTelemetrySample {
    pub fn validate(&self) -> Result<(), ClockDomainError> {
        if !self.nominal_sample_rate_hz.is_finite() || self.nominal_sample_rate_hz <= 0.0 {
            return Err(ClockDomainError::InvalidSampleRate {
                device_id: self.device_id,
                rate_hz: self.nominal_sample_rate_hz,
            });
        }
        if !self.measured_sample_rate_hz.is_finite() || self.measured_sample_rate_hz <= 0.0 {
            return Err(ClockDomainError::InvalidSampleRate {
                device_id: self.device_id,
                rate_hz: self.measured_sample_rate_hz,
            });
        }
        if !self.phase_error_frames.is_finite() {
            return Err(ClockDomainError::NonFiniteTelemetry {
                device_id: self.device_id,
                field_name: "相位误差 phase_error_frames",
            });
        }
        if !self.buffer_fill_ratio.is_finite()
            || self.buffer_fill_ratio < 0.0
            || self.buffer_fill_ratio > 1.0
        {
            return Err(ClockDomainError::InvalidBufferFillRatio {
                device_id: self.device_id,
                ratio: self.buffer_fill_ratio,
            });
        }
        Ok(())
    }

    pub fn ppm_offset(&self) -> f64 {
        ((self.measured_sample_rate_hz - self.nominal_sample_rate_hz) / self.nominal_sample_rate_hz)
            * 1_000_000.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterClockPolicy {
    pub hysteresis_score_margin: i32,
    pub max_allowed_jitter_ppm: f64,
    pub max_drift_ppm_before_switch: f64,
    pub min_dwell_time_ms: u64,
    pub require_output_capable: bool,
    pub allow_virtual_fallback: bool,
    pub prefer_shared_domain_group: bool,
}

impl MasterClockPolicy {
    pub fn validate(&self) -> Result<(), ClockDomainError> {
        if self.hysteresis_score_margin < 0 {
            return Err(ClockDomainError::InvalidPolicy {
                reason: "滞回分差阈值不能为负数",
            });
        }
        if !self.max_allowed_jitter_ppm.is_finite() || self.max_allowed_jitter_ppm < 0.0 {
            return Err(ClockDomainError::InvalidPolicy {
                reason: "最大允许抖动阈值必须为非负有限值",
            });
        }
        if !self.max_drift_ppm_before_switch.is_finite() || self.max_drift_ppm_before_switch <= 0.0
        {
            return Err(ClockDomainError::InvalidPolicy {
                reason: "切换前最大漂移阈值必须为正有限值",
            });
        }
        Ok(())
    }
}

impl Default for MasterClockPolicy {
    fn default() -> Self {
        Self {
            hysteresis_score_margin: 35,
            max_allowed_jitter_ppm: 60.0,
            max_drift_ppm_before_switch: 35.0,
            min_dwell_time_ms: 2_000,
            require_output_capable: true,
            allow_virtual_fallback: false,
            prefer_shared_domain_group: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MasterClockCandidateScore {
    pub device_id: AudioDeviceId,
    pub domain_id: ClockDomainId,
    pub source_kind: ClockSourceKind,
    pub stability_tier: ClockStabilityTier,
    pub score: i32,
    pub shared_domain_count: usize,
    pub jitter_ppm: f64,
    pub eligible: bool,
    pub reject_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplerSwitchPlan {
    pub device_id: AudioDeviceId,
    pub domain_id: ClockDomainId,
    pub from_mode: CompensationMode,
    pub to_mode: CompensationMode,
    pub target_ratio: f64,
    pub quality_tier: ResamplerQualityTier,
    pub crossfade_frames: u32,
    pub latency_delta_frames: i32,
    pub estimated_slew_ms: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DomainSyncSnapshot {
    pub domain_id: ClockDomainId,
    pub master_device_id: AudioDeviceId,
    pub member_device_ids: BTreeSet<AudioDeviceId>,
    pub compensation_mode: CompensationMode,
    pub health_state: SyncHealthState,
    pub current_ppm_offset: f64,
    pub peak_abs_ppm: f64,
    pub last_switch_ts_ms: u64,
    pub active_resampler_tier: ResamplerQualityTier,
    pub crossfade_remaining_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SwitchAuditEntry {
    pub ts_ms: u64,
    pub domain_id: ClockDomainId,
    pub device_id: AudioDeviceId,
    pub from_mode: CompensationMode,
    pub to_mode: CompensationMode,
    pub target_ratio: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSyncSummary {
    pub total_devices: usize,
    pub online_devices: usize,
    pub domain_count: usize,
    pub active_master_device_id: Option<AudioDeviceId>,
    pub compensated_device_count: usize,
    pub locked_domain_count: usize,
    pub drifting_or_slewing_domain_count: usize,
    pub lost_domain_count: usize,
    pub total_switch_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClockDomainError {
    EmptyDeviceRegistry,
    DuplicateDeviceId {
        device_id: AudioDeviceId,
    },
    UnknownDevice {
        device_id: AudioDeviceId,
    },
    DomainNotFound {
        domain_id: ClockDomainId,
    },
    InvalidDeviceLabel {
        device_id: AudioDeviceId,
    },
    InvalidSampleRate {
        device_id: AudioDeviceId,
        rate_hz: f64,
    },
    NonFiniteTelemetry {
        device_id: AudioDeviceId,
        field_name: &'static str,
    },
    InvalidBufferFillRatio {
        device_id: AudioDeviceId,
        ratio: f64,
    },
    InvalidPolicy {
        reason: &'static str,
    },
    NoEligibleMasterClock,
    SwitchDwellTimeActive {
        device_id: AudioDeviceId,
        remaining_ms: u64,
    },
}

impl fmt::Display for ClockDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceRegistry => write!(f, "时钟域设备注册表为空，无法执行主时钟选择"),
            Self::DuplicateDeviceId { device_id } => {
                write!(f, "设备编号 {} 重复注册到时钟域协调器", device_id.0)
            }
            Self::UnknownDevice { device_id } => {
                write!(f, "未找到编号为 {} 的音频设备描述符", device_id.0)
            }
            Self::DomainNotFound { domain_id } => {
                write!(f, "未找到编号为 {} 的时钟域状态快照", domain_id.0)
            }
            Self::InvalidDeviceLabel { device_id } => {
                write!(f, "设备编号 {} 的名称不能为空", device_id.0)
            }
            Self::InvalidSampleRate { device_id, rate_hz } => {
                write!(f, "设备 {} 的采样率非法：{}", device_id.0, rate_hz)
            }
            Self::NonFiniteTelemetry {
                device_id,
                field_name,
            } => {
                write!(
                    f,
                    "设备 {} 的遥测字段 {} 包含非有限数值",
                    device_id.0, field_name
                )
            }
            Self::InvalidBufferFillRatio { device_id, ratio } => {
                write!(f, "设备 {} 的缓冲区填充率超出范围：{}", device_id.0, ratio)
            }
            Self::InvalidPolicy { reason } => write!(f, "主时钟策略参数无效：{}", reason),
            Self::NoEligibleMasterClock => {
                write!(f, "当前没有满足策略要求的可用硬件主时钟设备")
            }
            Self::SwitchDwellTimeActive {
                device_id,
                remaining_ms,
            } => {
                write!(
                    f,
                    "设备 {} 仍处于主时钟或补偿切换冷却期，剩余 {} 毫秒",
                    device_id.0, remaining_ms
                )
            }
        }
    }
}

impl std::error::Error for ClockDomainError {}

#[derive(Debug, Clone)]
pub struct CoreAudioClockDomainCoordinator {
    policy: MasterClockPolicy,
    devices: BTreeMap<AudioDeviceId, DeviceClockDescriptor>,
    domains: BTreeMap<ClockDomainId, DomainSyncSnapshot>,
    telemetry: BTreeMap<AudioDeviceId, DriftTelemetrySample>,
    active_master_id: Option<AudioDeviceId>,
    last_master_switch_ms: u64,
    audit_log: Vec<SwitchAuditEntry>,
}

impl CoreAudioClockDomainCoordinator {
    pub fn new(policy: MasterClockPolicy) -> Result<Self, ClockDomainError> {
        policy.validate()?;
        Ok(Self {
            policy,
            devices: BTreeMap::new(),
            domains: BTreeMap::new(),
            telemetry: BTreeMap::new(),
            active_master_id: None,
            last_master_switch_ms: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &MasterClockPolicy {
        &self.policy
    }

    pub fn active_master_id(&self) -> Option<AudioDeviceId> {
        self.active_master_id
    }

    pub fn devices(&self) -> &BTreeMap<AudioDeviceId, DeviceClockDescriptor> {
        &self.devices
    }

    pub fn domains(&self) -> &BTreeMap<ClockDomainId, DomainSyncSnapshot> {
        &self.domains
    }

    pub fn audit_log(&self) -> &[SwitchAuditEntry] {
        &self.audit_log
    }

    pub fn register_device(&mut self, desc: DeviceClockDescriptor) -> Result<(), ClockDomainError> {
        desc.validate()?;
        if self.devices.contains_key(&desc.device_id) {
            return Err(ClockDomainError::DuplicateDeviceId {
                device_id: desc.device_id,
            });
        }
        let domain_id = desc.domain_id;
        let device_id = desc.device_id;
        self.devices.insert(device_id, desc);
        self.domains
            .entry(domain_id)
            .and_modify(|snap| {
                snap.member_device_ids.insert(device_id);
            })
            .or_insert_with(|| DomainSyncSnapshot {
                domain_id,
                master_device_id: device_id,
                member_device_ids: BTreeSet::from([device_id]),
                compensation_mode: CompensationMode::HardwareLocked,
                health_state: SyncHealthState::Locked,
                current_ppm_offset: 0.0,
                peak_abs_ppm: 0.0,
                last_switch_ts_ms: 0,
                active_resampler_tier: ResamplerQualityTier::Off,
                crossfade_remaining_frames: 0,
            });
        Ok(())
    }

    pub fn set_device_online(
        &mut self,
        device_id: AudioDeviceId,
        online: bool,
    ) -> Result<(), ClockDomainError> {
        let dev = self
            .devices
            .get_mut(&device_id)
            .ok_or(ClockDomainError::UnknownDevice { device_id })?;
        dev.online = online;
        Ok(())
    }

    pub fn evaluate_master_candidates(
        &self,
    ) -> Result<Vec<MasterClockCandidateScore>, ClockDomainError> {
        if self.devices.is_empty() {
            return Err(ClockDomainError::EmptyDeviceRegistry);
        }

        let mut domain_counts: BTreeMap<ClockDomainId, usize> = BTreeMap::new();
        for dev in self.devices.values() {
            if dev.online {
                *domain_counts.entry(dev.domain_id).or_insert(0) += 1;
            }
        }

        let mut scores = Vec::with_capacity(self.devices.len());
        for dev in self.devices.values() {
            let shared_domain_count = *domain_counts.get(&dev.domain_id).unwrap_or(&0);
            let mut reject_reason = None;

            if !dev.online {
                reject_reason = Some(String::from("设备当前处于离线状态"));
            } else if self.policy.require_output_capable && !dev.is_output {
                reject_reason = Some(String::from("策略要求主时钟具备输出能力"));
            } else if dev.source_kind.is_virtual() && !self.policy.allow_virtual_fallback {
                reject_reason = Some(String::from("策略禁止将虚拟回环设备选为主时钟"));
            } else if dev.jitter_ppm > self.policy.max_allowed_jitter_ppm {
                reject_reason = Some(format!(
                    "设备抖动 {:.2} ppm 超过策略上限 {:.2} ppm",
                    dev.jitter_ppm, self.policy.max_allowed_jitter_ppm
                ));
            }

            let mut score = dev.source_kind.base_priority() + dev.priority_weight;
            if self.policy.prefer_shared_domain_group && shared_domain_count > 1 {
                score += (shared_domain_count.saturating_sub(1) as i32) * 40;
            }
            if dev.supports_hw_drift_correction {
                score += 15;
            }
            let jitter_penalty = (dev.jitter_ppm * 3.0).round() as i32;
            score -= jitter_penalty;
            let abs_ppm = dev.instantaneous_ppm_offset().abs();
            score -= (abs_ppm * 2.0).round() as i32;

            scores.push(MasterClockCandidateScore {
                device_id: dev.device_id,
                domain_id: dev.domain_id,
                source_kind: dev.source_kind,
                stability_tier: dev.source_kind.stability_tier(),
                score,
                shared_domain_count,
                jitter_ppm: dev.jitter_ppm,
                eligible: reject_reason.is_none(),
                reject_reason,
            });
        }

        scores.sort_by(|a, b| {
            b.eligible
                .cmp(&a.eligible)
                .then_with(|| b.score.cmp(&a.score))
                .then_with(|| b.stability_tier.cmp(&a.stability_tier))
                .then_with(|| a.device_id.cmp(&b.device_id))
        });

        Ok(scores)
    }

    pub fn select_master_clock(&mut self, now_ms: u64) -> Result<AudioDeviceId, ClockDomainError> {
        let candidates = self.evaluate_master_candidates()?;
        let best = candidates
            .iter()
            .find(|c| c.eligible)
            .ok_or(ClockDomainError::NoEligibleMasterClock)?;

        let chosen_id = match self.active_master_id {
            None => {
                self.last_master_switch_ms = now_ms;
                best.device_id
            }
            Some(current_id) if current_id == best.device_id => current_id,
            Some(current_id) => {
                let current_entry = candidates.iter().find(|c| c.device_id == current_id);
                match current_entry {
                    Some(curr) if curr.eligible => {
                        let elapsed = now_ms.saturating_sub(self.last_master_switch_ms);
                        let margin = best.score.saturating_sub(curr.score);
                        if elapsed >= self.policy.min_dwell_time_ms
                            && margin >= self.policy.hysteresis_score_margin
                        {
                            self.last_master_switch_ms = now_ms;
                            best.device_id
                        } else {
                            current_id
                        }
                    }
                    _ => {
                        self.last_master_switch_ms = now_ms;
                        best.device_id
                    }
                }
            }
        };

        self.active_master_id = Some(chosen_id);
        let master_domain = self.devices.get(&chosen_id).map(|d| d.domain_id);
        if let Some(domain_id) = master_domain {
            for (did, snap) in self.domains.iter_mut() {
                if *did == domain_id {
                    snap.master_device_id = chosen_id;
                    snap.compensation_mode = CompensationMode::HardwareLocked;
                    snap.active_resampler_tier = ResamplerQualityTier::Off;
                    snap.health_state = SyncHealthState::Locked;
                }
            }
        }
        Ok(chosen_id)
    }

    pub fn ingest_drift_telemetry(
        &mut self,
        sample: DriftTelemetrySample,
    ) -> Result<SyncHealthState, ClockDomainError> {
        sample.validate()?;
        if !self.devices.contains_key(&sample.device_id) {
            return Err(ClockDomainError::UnknownDevice {
                device_id: sample.device_id,
            });
        }
        let ppm = sample.ppm_offset();
        let abs_ppm = ppm.abs();
        let health = if sample.underrun_count > 3 || sample.overrun_count > 3 {
            SyncHealthState::ClockLost
        } else if abs_ppm >= DEFAULT_RESYNC_PPM_LIMIT {
            SyncHealthState::Resyncing
        } else if abs_ppm >= DEFAULT_SLEW_PPM_LIMIT {
            SyncHealthState::Slewing
        } else if abs_ppm > DEFAULT_LOCKED_PPM_LIMIT {
            SyncHealthState::Drifting
        } else {
            SyncHealthState::Locked
        };

        if let Some(dev) = self.devices.get_mut(&sample.device_id) {
            dev.measured_sample_rate_hz = sample.measured_sample_rate_hz;
        }
        if let Some(snap) = self.domains.get_mut(&sample.domain_id) {
            snap.current_ppm_offset = ppm;
            if abs_ppm > snap.peak_abs_ppm {
                snap.peak_abs_ppm = abs_ppm;
            }
            snap.health_state = health;
        }
        self.telemetry.insert(sample.device_id, sample);
        Ok(health)
    }

    pub fn plan_compensation_switch(
        &self,
        device_id: AudioDeviceId,
        now_ms: u64,
    ) -> Result<ResamplerSwitchPlan, ClockDomainError> {
        let dev = self
            .devices
            .get(&device_id)
            .ok_or(ClockDomainError::UnknownDevice { device_id })?;
        let snap = self
            .domains
            .get(&dev.domain_id)
            .ok_or(ClockDomainError::DomainNotFound {
                domain_id: dev.domain_id,
            })?;

        let master_domain = self
            .active_master_id
            .and_then(|mid| self.devices.get(&mid))
            .map(|d| d.domain_id);

        let same_domain_as_master = master_domain == Some(dev.domain_id);
        let ppm = self
            .telemetry
            .get(&device_id)
            .map(|t| t.ppm_offset())
            .unwrap_or_else(|| dev.instantaneous_ppm_offset());
        let abs_ppm = ppm.abs();

        let (to_mode, quality_tier, crossfade_frames, estimated_slew_ms, reason) =
            if same_domain_as_master && abs_ppm <= DEFAULT_LOCKED_PPM_LIMIT {
                (
                    CompensationMode::HardwareLocked,
                    ResamplerQualityTier::Off,
                    0,
                    0,
                    String::from("与主时钟同域且漂移在锁定容差内"),
                )
            } else if abs_ppm <= DEFAULT_SLEW_PPM_LIMIT && dev.supports_hw_drift_correction {
                (
                    CompensationMode::CoreAudioDriftCorrection,
                    ResamplerQualityTier::BalancedCubic,
                    DEFAULT_CROSSFADE_FRAMES_FAST,
                    80,
                    String::from("跨时钟域轻微漂移，启用 CoreAudio 内建漂移校正"),
                )
            } else if abs_ppm <= DEFAULT_RESYNC_PPM_LIMIT {
                (
                    CompensationMode::AdaptiveSrcWindowed,
                    ResamplerQualityTier::HighPrecisionSinc,
                    DEFAULT_CROSSFADE_FRAMES_MEDIUM,
                    220,
                    String::from("跨时钟域显著漂移，切换至窗口化自适应重采样补偿"),
                )
            } else {
                (
                    CompensationMode::ManualResampleBypass,
                    ResamplerQualityTier::LowLatencyLinear,
                    DEFAULT_CROSSFADE_FRAMES_SLOW,
                    400,
                    String::from("时钟漂移超出自适应窗口，进入旁路重同步保护模式"),
                )
            };

        if to_mode != snap.compensation_mode && snap.last_switch_ts_ms > 0 {
            let elapsed = now_ms.saturating_sub(snap.last_switch_ts_ms);
            if elapsed < self.policy.min_dwell_time_ms {
                return Err(ClockDomainError::SwitchDwellTimeActive {
                    device_id,
                    remaining_ms: self.policy.min_dwell_time_ms.saturating_sub(elapsed),
                });
            }
        }

        let raw_ratio = 1.0 + (ppm / 1_000_000.0);
        let target_ratio =
            raw_ratio.clamp(1.0 - DEFAULT_MAX_RATIO_DELTA, 1.0 + DEFAULT_MAX_RATIO_DELTA);
        let latency_delta_frames = quality_tier.latency_frames() as i32
            - snap.active_resampler_tier.latency_frames() as i32;

        Ok(ResamplerSwitchPlan {
            device_id,
            domain_id: dev.domain_id,
            from_mode: snap.compensation_mode,
            to_mode,
            target_ratio,
            quality_tier,
            crossfade_frames,
            latency_delta_frames,
            estimated_slew_ms,
            reason,
        })
    }

    pub fn apply_compensation_switch(
        &mut self,
        plan: &ResamplerSwitchPlan,
        now_ms: u64,
    ) -> Result<(), ClockDomainError> {
        let snap =
            self.domains
                .get_mut(&plan.domain_id)
                .ok_or(ClockDomainError::DomainNotFound {
                    domain_id: plan.domain_id,
                })?;
        snap.compensation_mode = plan.to_mode;
        snap.active_resampler_tier = plan.quality_tier;
        snap.crossfade_remaining_frames = plan.crossfade_frames;
        snap.last_switch_ts_ms = now_ms;
        if plan.to_mode == CompensationMode::HardwareLocked {
            snap.health_state = SyncHealthState::Locked;
        } else if plan.to_mode == CompensationMode::ManualResampleBypass {
            snap.health_state = SyncHealthState::Resyncing;
        } else {
            snap.health_state = SyncHealthState::Slewing;
        }

        self.audit_log.push(SwitchAuditEntry {
            ts_ms: now_ms,
            domain_id: plan.domain_id,
            device_id: plan.device_id,
            from_mode: plan.from_mode,
            to_mode: plan.to_mode,
            target_ratio: plan.target_ratio,
            reason: plan.reason.clone(),
        });
        Ok(())
    }

    pub fn handle_master_loss(
        &mut self,
        failed_master_id: AudioDeviceId,
        now_ms: u64,
    ) -> Result<AudioDeviceId, ClockDomainError> {
        let failed_domain = self
            .devices
            .get(&failed_master_id)
            .ok_or(ClockDomainError::UnknownDevice {
                device_id: failed_master_id,
            })?
            .domain_id;

        if let Some(dev) = self.devices.get_mut(&failed_master_id) {
            dev.online = false;
        }
        if let Some(snap) = self.domains.get_mut(&failed_domain) {
            snap.health_state = SyncHealthState::ClockLost;
        }

        let new_master = self.select_master_clock(now_ms)?;
        let new_domain = self
            .devices
            .get(&new_master)
            .ok_or(ClockDomainError::UnknownDevice {
                device_id: new_master,
            })?
            .domain_id;

        if let Some(snap) = self.domains.get_mut(&new_domain) {
            snap.health_state = SyncHealthState::FallbackMaster;
            snap.last_switch_ts_ms = now_ms;
        }
        Ok(new_master)
    }

    pub fn advance_crossfade(
        &mut self,
        domain_id: ClockDomainId,
        processed_frames: u32,
    ) -> Result<u32, ClockDomainError> {
        let snap = self
            .domains
            .get_mut(&domain_id)
            .ok_or(ClockDomainError::DomainNotFound { domain_id })?;
        snap.crossfade_remaining_frames = snap
            .crossfade_remaining_frames
            .saturating_sub(processed_frames);
        if snap.crossfade_remaining_frames == 0
            && matches!(snap.health_state, SyncHealthState::Slewing)
        {
            snap.health_state = SyncHealthState::Locked;
        }
        Ok(snap.crossfade_remaining_frames)
    }

    pub fn sync_summary(&self) -> ClockSyncSummary {
        let total_devices = self.devices.len();
        let online_devices = self.devices.values().filter(|d| d.online).count();
        let domain_count = self.domains.len();
        let mut compensated_device_count = 0usize;
        let mut locked_domain_count = 0usize;
        let mut drifting_or_slewing_domain_count = 0usize;
        let mut lost_domain_count = 0usize;

        for snap in self.domains.values() {
            if snap.compensation_mode != CompensationMode::HardwareLocked {
                compensated_device_count += snap.member_device_ids.len();
            }
            match snap.health_state {
                SyncHealthState::Locked | SyncHealthState::FallbackMaster => {
                    locked_domain_count += 1;
                }
                SyncHealthState::Drifting
                | SyncHealthState::Slewing
                | SyncHealthState::Resyncing => {
                    drifting_or_slewing_domain_count += 1;
                }
                SyncHealthState::ClockLost => {
                    lost_domain_count += 1;
                }
            }
        }

        ClockSyncSummary {
            total_devices,
            online_devices,
            domain_count,
            active_master_device_id: self.active_master_id,
            compensated_device_count,
            locked_domain_count,
            drifting_or_slewing_domain_count,
            lost_domain_count,
            total_switch_count: self.audit_log.len(),
        }
    }
}

#[cfg(test)]
mod tests;
