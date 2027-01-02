use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreAudioTransportKind {
    Thunderbolt,
    Pci,
    BuiltIn,
    Avb,
    Usb,
    Virtual,
    Bluetooth,
}

impl CoreAudioTransportKind {
    pub fn clock_stability_rank(self) -> u8 {
        match self {
            Self::Thunderbolt => 70,
            Self::Pci => 65,
            Self::BuiltIn => 55,
            Self::Avb => 50,
            Self::Usb => 40,
            Self::Virtual => 20,
            Self::Bluetooth => 10,
        }
    }

    pub fn is_unreliable_master(self) -> bool {
        matches!(self, Self::Virtual | Self::Bluetooth)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Thunderbolt => "雷雳接口",
            Self::Pci => "PCIe接口",
            Self::BuiltIn => "内建音频",
            Self::Avb => "AVB以太网音频",
            Self::Usb => "USB音频接口",
            Self::Virtual => "虚拟音频驱动",
            Self::Bluetooth => "蓝牙音频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockSourceQuality {
    ExternalWordClock,
    AvbGptp,
    SpdifOrAdat,
    InternalCrystal,
    SoftwareVirtual,
}

impl ClockSourceQuality {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::ExternalWordClock => 100,
            Self::AvbGptp => 85,
            Self::SpdifOrAdat => 75,
            Self::InternalCrystal => 50,
            Self::SoftwareVirtual => 15,
        }
    }

    pub fn is_external_sync(self) -> bool {
        matches!(
            self,
            Self::ExternalWordClock | Self::AvbGptp | Self::SpdifOrAdat
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriftCompensationQuality {
    Min,
    Low,
    Medium,
    High,
    Max,
}

impl DriftCompensationQuality {
    pub fn coreaudio_quality_value(self) -> u32 {
        match self {
            Self::Min => 0,
            Self::Low => 32,
            Self::Medium => 64,
            Self::High => 96,
            Self::Max => 127,
        }
    }

    pub fn estimated_src_latency_frames(self) -> u32 {
        match self {
            Self::Min => 8,
            Self::Low => 16,
            Self::Medium => 32,
            Self::High => 64,
            Self::Max => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriftQualityProfile {
    LowLatencyLive,
    BalancedStudio,
    MasteringHighQuality,
}

impl DriftQualityProfile {
    pub fn recommended_quality(self) -> DriftCompensationQuality {
        match self {
            Self::LowLatencyLive => DriftCompensationQuality::Low,
            Self::BalancedStudio => DriftCompensationQuality::Medium,
            Self::MasteringHighQuality => DriftCompensationQuality::High,
        }
    }

    pub fn minimum_acceptable_quality(self) -> DriftCompensationQuality {
        match self {
            Self::LowLatencyLive => DriftCompensationQuality::Min,
            Self::BalancedStudio => DriftCompensationQuality::Low,
            Self::MasteringHighQuality => DriftCompensationQuality::High,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MasterClockSelectionPolicy {
    ExplicitUid(String),
    PreferExternalHardwareSync,
    LowestMeasuredLatency,
    FirstActiveSubDevice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleRateSyncPolicy {
    StrictExactMatch,
    AutoRetuneIfSupported,
    FallbackToCommonRate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DriftEnforcementMode {
    StrictValidate,
    AutoNormalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAudioSubDevice {
    pub uid: String,
    pub display_name: String,
    pub transport: CoreAudioTransportKind,
    pub clock_domain_id: u32,
    pub clock_source: ClockSourceQuality,
    pub nominal_sample_rate_hz: u32,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub input_channels: u16,
    pub output_channels: u16,
    pub io_buffer_frames: u32,
    pub safety_offset_frames: u32,
    pub device_latency_frames: u32,
    pub is_active: bool,
    pub drift_compensation_enabled: bool,
    pub drift_compensation_quality: DriftCompensationQuality,
    pub measured_drift_ppm: i32,
    pub hardware_clock_locked: bool,
}

impl CoreAudioSubDevice {
    pub fn total_channel_count(&self) -> u32 {
        u32::from(self.input_channels) + u32::from(self.output_channels)
    }

    pub fn supports_sample_rate(&self, sample_rate_hz: u32) -> bool {
        self.supported_sample_rates_hz.contains(&sample_rate_hz)
    }

    pub fn base_latency_frames(&self) -> u32 {
        self.device_latency_frames
            .saturating_add(self.safety_offset_frames)
    }

    pub fn shares_locked_clock_domain_with(&self, master: &Self) -> bool {
        self.clock_domain_id != 0
            && self.clock_domain_id == master.clock_domain_id
            && self.hardware_clock_locked
            && master.hardware_clock_locked
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateClockPolicy {
    pub target_sample_rate_hz: u32,
    pub master_selection: MasterClockSelectionPolicy,
    pub sample_rate_sync: SampleRateSyncPolicy,
    pub drift_mode: DriftEnforcementMode,
    pub drift_quality_profile: DriftQualityProfile,
    pub warn_drift_ppm: u32,
    pub max_drift_ppm: u32,
    pub max_aggregate_latency_frames: Option<u32>,
    pub allow_bluetooth_master: bool,
    pub allow_stacked_aggregate: bool,
}

impl Default for AggregateClockPolicy {
    fn default() -> Self {
        Self {
            target_sample_rate_hz: 48_000,
            master_selection: MasterClockSelectionPolicy::PreferExternalHardwareSync,
            sample_rate_sync: SampleRateSyncPolicy::AutoRetuneIfSupported,
            drift_mode: DriftEnforcementMode::AutoNormalize,
            drift_quality_profile: DriftQualityProfile::BalancedStudio,
            warn_drift_ppm: 50,
            max_drift_ppm: 250,
            max_aggregate_latency_frames: None,
            allow_bluetooth_master: false,
            allow_stacked_aggregate: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateDeviceSpec {
    pub aggregate_uid: String,
    pub display_name: String,
    pub is_stacked_aggregate: bool,
    pub sub_devices: Vec<CoreAudioSubDevice>,
    pub policy: AggregateClockPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregateDiagnostic {
    pub severity: DiagnosticSeverity,
    pub sub_device_uid: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleRateRetuneAction {
    pub sub_device_uid: String,
    pub from_rate_hz: u32,
    pub to_rate_hz: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubDeviceDriftDecision {
    pub sub_device_uid: String,
    pub is_master_clock: bool,
    pub shares_master_clock_domain: bool,
    pub required_drift_enabled: bool,
    pub resolved_drift_quality: Option<DriftCompensationQuality>,
    pub estimated_src_latency_frames: u32,
    pub total_path_latency_frames: u32,
    pub alignment_compensation_frames: u32,
    pub measured_drift_ppm: i32,
    pub one_frame_drift_interval_ms: Option<u64>,
    pub frames_drift_per_minute_x100: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAggregateClockPlan {
    pub aggregate_uid: String,
    pub master_clock_uid: String,
    pub resolved_sample_rate_hz: u32,
    pub common_supported_rates_hz: BTreeSet<u32>,
    pub retune_actions: Vec<SampleRateRetuneAction>,
    pub drift_decisions: BTreeMap<String, SubDeviceDriftDecision>,
    pub max_path_latency_frames: u32,
    pub max_path_latency_micros: u64,
    pub active_sub_device_count: usize,
    pub drift_corrected_sub_device_count: usize,
    pub diagnostics: Vec<AggregateDiagnostic>,
    pub plan_fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AggregateClockError {
    EmptyAggregateUid,
    EmptyAggregateName,
    StackedAggregateNotAllowed {
        aggregate_uid: String,
    },
    TooFewSubDevices {
        found: usize,
    },
    NoActiveSubDevices,
    InvalidSubDeviceUid {
        index: usize,
    },
    DuplicateSubDeviceUid {
        uid: String,
    },
    EmptySubDeviceName {
        uid: String,
    },
    SubDeviceZeroChannels {
        uid: String,
    },
    InvalidSampleRate {
        uid: Option<String>,
        rate_hz: u32,
    },
    EmptySupportedSampleRates {
        uid: String,
    },
    InvalidBufferFrames {
        uid: String,
        frames: u32,
    },
    InvalidDriftThresholds {
        warn_ppm: u32,
        max_ppm: u32,
    },
    ExplicitMasterNotFound {
        uid: String,
    },
    ExplicitMasterInactive {
        uid: String,
    },
    BluetoothMasterDisallowed {
        uid: String,
    },
    NoCommonSampleRate {
        target_hz: u32,
    },
    SampleRateUnsupported {
        uid: String,
        target_hz: u32,
    },
    SampleRateMismatchStrict {
        uid: String,
        current_hz: u32,
        target_hz: u32,
    },
    MasterDriftCompensationForbidden {
        uid: String,
    },
    MissingDriftCompensationStrict {
        uid: String,
    },
    RedundantDriftCompensationStrict {
        uid: String,
        clock_domain_id: u32,
    },
    DriftQualityBelowProfileStrict {
        uid: String,
        current: DriftCompensationQuality,
        minimum: DriftCompensationQuality,
    },
    DriftExceedsMaxLimit {
        uid: String,
        measured_abs_ppm: u32,
        max_ppm: u32,
    },
    AggregateLatencyExceedsBudget {
        computed_frames: u32,
        max_frames: u32,
    },
    DuplicateRegistryEntry {
        aggregate_uid: String,
    },
    InvalidRuntimeWindow {
        min_samples: usize,
    },
}

impl AggregateClockError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyAggregateUid => "聚合设备唯一标识符不能为空或仅含空白字符".to_string(),
            Self::EmptyAggregateName => "聚合设备显示名称不能为空或仅含空白字符".to_string(),
            Self::StackedAggregateNotAllowed { aggregate_uid } => format!(
                "聚合设备“{}”启用了嵌套堆叠聚合，当前策略禁止堆叠聚合设备以防时钟链不稳定",
                aggregate_uid
            ),
            Self::TooFewSubDevices { found } => {
                format!("聚合设备至少需要包含 1 个子设备，当前仅配置了 {} 个", found)
            }
            Self::NoActiveSubDevices => "聚合设备中不存在处于在线活跃状态的子设备".to_string(),
            Self::InvalidSubDeviceUid { index } => format!(
                "第 {} 个子设备的唯一标识符为空或包含首尾空白字符",
                index + 1
            ),
            Self::DuplicateSubDeviceUid { uid } => {
                format!("聚合设备中存在重复的子设备唯一标识符“{}”", uid)
            }
            Self::EmptySubDeviceName { uid } => {
                format!("子设备“{}”的显示名称不能为空或仅含空白字符", uid)
            }
            Self::SubDeviceZeroChannels { uid } => {
                format!("子设备“{}”的输入与输出通道数均为 0，无法参与音频流", uid)
            }
            Self::InvalidSampleRate { uid, rate_hz } => match uid {
                Some(id) => format!(
                    "子设备“{}”声明了非法采样率 {} Hz（合法范围为 8000 至 768000 Hz）",
                    id, rate_hz
                ),
                None => format!(
                    "目标采样率 {} Hz 非法（合法范围为 8000 至 768000 Hz）",
                    rate_hz
                ),
            },
            Self::EmptySupportedSampleRates { uid } => {
                format!("子设备“{}”的支持采样率列表为空", uid)
            }
            Self::InvalidBufferFrames { uid, frames } => format!(
                "子设备“{}”的 I/O 缓冲帧数 {} 非法（合法范围为 16 至 8192 帧）",
                uid, frames
            ),
            Self::InvalidDriftThresholds { warn_ppm, max_ppm } => format!(
                "时钟漂移阈值配置非法：告警阈值 {} ppm 不得大于或等于硬上限 {} ppm，且均须大于 0",
                warn_ppm, max_ppm
            ),
            Self::ExplicitMasterNotFound { uid } => {
                format!("显式指定的主时钟子设备“{}”不在聚合设备子设备列表中", uid)
            }
            Self::ExplicitMasterInactive { uid } => {
                format!("显式指定的主时钟子设备“{}”当前处于离线非活跃状态", uid)
            }
            Self::BluetoothMasterDisallowed { uid } => format!(
                "子设备“{}”为蓝牙音频设备，当前策略禁止将其选为聚合主时钟源",
                uid
            ),
            Self::NoCommonSampleRate { target_hz } => format!(
                "所有活跃子设备不存在公共支持的采样率，无法在目标采样率 {} Hz 下达成一致",
                target_hz
            ),
            Self::SampleRateUnsupported { uid, target_hz } => {
                format!("子设备“{}”不支持目标采样率 {} Hz", uid, target_hz)
            }
            Self::SampleRateMismatchStrict {
                uid,
                current_hz,
                target_hz,
            } => format!(
                "严格采样率一致模式下，子设备“{}”当前采样率 {} Hz 与目标采样率 {} Hz 不一致",
                uid, current_hz, target_hz
            ),
            Self::MasterDriftCompensationForbidden { uid } => format!(
                "主时钟子设备“{}”严禁启用软件漂移校正（Drift Correction）",
                uid
            ),
            Self::MissingDriftCompensationStrict { uid } => format!(
                "严格漂移校验模式下，独立时钟域子设备“{}”必须启用漂移校正（Drift Correction）",
                uid
            ),
            Self::RedundantDriftCompensationStrict {
                uid,
                clock_domain_id,
            } => format!(
                "严格漂移校验模式下，子设备“{}”已与主时钟共享硬件锁相时钟域 #{}，不应重复启用软件漂移校正",
                uid, clock_domain_id
            ),
            Self::DriftQualityBelowProfileStrict {
                uid,
                current,
                minimum,
            } => format!(
                "严格漂移校验模式下，子设备“{}”的漂移校正质量档位（{}）低于策略要求下限（{}）",
                uid,
                current.coreaudio_quality_value(),
                minimum.coreaudio_quality_value()
            ),
            Self::DriftExceedsMaxLimit {
                uid,
                measured_abs_ppm,
                max_ppm,
            } => format!(
                "子设备“{}”实测时钟漂移 {} ppm 超过允许硬上限 {} ppm",
                uid, measured_abs_ppm, max_ppm
            ),
            Self::AggregateLatencyExceedsBudget {
                computed_frames,
                max_frames,
            } => format!(
                "聚合设备最大路径对齐延迟 {} 帧超出策略预算上限 {} 帧",
                computed_frames, max_frames
            ),
            Self::DuplicateRegistryEntry { aggregate_uid } => {
                format!(
                    "聚合设备注册表中已存在唯一标识符为“{}”的规范记录",
                    aggregate_uid
                )
            }
            Self::InvalidRuntimeWindow { min_samples } => format!(
                "运行期时钟健康评估窗口参数非法：至少需要 {} 条有效采样记录",
                min_samples
            ),
        }
    }
}

impl fmt::Display for AggregateClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for AggregateClockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeClockHealthLevel {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeClockAction {
    KeepRunning,
    IncreaseDriftQuality,
    ReElectMasterClock,
    RebuildAggregateDevice,
    StopStream,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeClockDriftSample {
    pub timestamp_ms: u64,
    pub sub_device_uid: String,
    pub measured_drift_ppm: i32,
    pub sample_rate_changed: bool,
    pub master_disconnected: bool,
    pub src_buffer_underrun_count: u32,
    pub src_buffer_overrun_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeClockHealthReport {
    pub level: RuntimeClockHealthLevel,
    pub recommended_action: RuntimeClockAction,
    pub peak_abs_drift_ppm: u32,
    pub total_src_glitches: u64,
    pub affected_sub_devices: BTreeSet<String>,
    pub diagnostics: Vec<AggregateDiagnostic>,
}

pub fn frames_to_micros(frames: u32, sample_rate_hz: u32) -> Result<u64, AggregateClockError> {
    if !is_valid_sample_rate(sample_rate_hz) {
        return Err(AggregateClockError::InvalidSampleRate {
            uid: None,
            rate_hz: sample_rate_hz,
        });
    }
    let numerator = u128::from(frames) * 1_000_000u128;
    let denom = u128::from(sample_rate_hz);
    let rounded = (numerator + denom / 2) / denom;
    Ok(rounded as u64)
}

pub fn compute_one_frame_drift_interval_ms(abs_drift_ppm: u32, sample_rate_hz: u32) -> Option<u64> {
    if abs_drift_ppm == 0 || !is_valid_sample_rate(sample_rate_hz) {
        return None;
    }
    let numerator = 1_000_000_000u128;
    let denom = u128::from(sample_rate_hz) * u128::from(abs_drift_ppm);
    if denom == 0 {
        return None;
    }
    let ms = numerator.div_ceil(denom);
    Some(ms as u64)
}

pub fn compute_frames_drift_per_minute_x100(abs_drift_ppm: u32, sample_rate_hz: u32) -> u64 {
    if abs_drift_ppm == 0 || !is_valid_sample_rate(sample_rate_hz) {
        return 0;
    }
    let numerator = u128::from(sample_rate_hz) * 60u128 * u128::from(abs_drift_ppm) * 100u128;
    let denom = 1_000_000u128;
    ((numerator + denom / 2) / denom) as u64
}

pub fn validate_and_resolve_aggregate_clock(
    spec: &AggregateDeviceSpec,
) -> Result<ResolvedAggregateClockPlan, AggregateClockError> {
    validate_spec_basics(spec)?;

    let active_devices: Vec<&CoreAudioSubDevice> = spec
        .sub_devices
        .iter()
        .filter(|dev| dev.is_active)
        .collect();

    if active_devices.is_empty() {
        return Err(AggregateClockError::NoActiveSubDevices);
    }

    let mut diagnostics = Vec::new();
    for dev in &spec.sub_devices {
        if !dev.is_active {
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Info,
                sub_device_uid: Some(dev.uid.clone()),
                message_zh: format!(
                    "子设备“{}”（{}）当前离线，已跳过本次主时钟与漂移调度",
                    dev.display_name, dev.uid
                ),
            });
        }
    }

    let common_rates = compute_common_supported_rates(&active_devices);
    let resolved_rate = resolve_target_sample_rate(
        spec.policy.target_sample_rate_hz,
        spec.policy.sample_rate_sync,
        &active_devices,
        &common_rates,
        &mut diagnostics,
    )?;

    let mut retune_actions = Vec::new();
    for dev in &active_devices {
        if !dev.supports_sample_rate(resolved_rate) {
            return Err(AggregateClockError::SampleRateUnsupported {
                uid: dev.uid.clone(),
                target_hz: resolved_rate,
            });
        }
        if dev.nominal_sample_rate_hz != resolved_rate {
            match spec.policy.sample_rate_sync {
                SampleRateSyncPolicy::StrictExactMatch => {
                    return Err(AggregateClockError::SampleRateMismatchStrict {
                        uid: dev.uid.clone(),
                        current_hz: dev.nominal_sample_rate_hz,
                        target_hz: resolved_rate,
                    });
                }
                SampleRateSyncPolicy::AutoRetuneIfSupported
                | SampleRateSyncPolicy::FallbackToCommonRate => {
                    retune_actions.push(SampleRateRetuneAction {
                        sub_device_uid: dev.uid.clone(),
                        from_rate_hz: dev.nominal_sample_rate_hz,
                        to_rate_hz: resolved_rate,
                    });
                    diagnostics.push(AggregateDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        sub_device_uid: Some(dev.uid.clone()),
                        message_zh: format!(
                            "子设备“{}”当前采样率 {} Hz 将同步切换至 {} Hz",
                            dev.uid, dev.nominal_sample_rate_hz, resolved_rate
                        ),
                    });
                }
            }
        }
    }

    let master_dev = select_master_clock(spec, &active_devices, &mut diagnostics)?;

    if master_dev.transport.is_unreliable_master() {
        diagnostics.push(AggregateDiagnostic {
            severity: DiagnosticSeverity::Warning,
            sub_device_uid: Some(master_dev.uid.clone()),
            message_zh: format!(
                "主时钟子设备“{}”使用{}传输，建议在专业录音场景优先采用雷雳、PCIe 或硬件字时钟设备作为主时钟",
                master_dev.uid,
                master_dev.transport.label_zh()
            ),
        });
    }

    let mut raw_decisions: BTreeMap<String, SubDeviceDriftDecision> = BTreeMap::new();
    let mut max_path_latency_frames = 0u32;
    let mut drift_corrected_count = 0usize;

    for dev in &active_devices {
        let is_master = dev.uid == master_dev.uid;
        let shares_domain = !is_master && dev.shares_locked_clock_domain_with(master_dev);
        let measured_abs_ppm = dev.measured_drift_ppm.unsigned_abs();

        if !is_master && measured_abs_ppm > spec.policy.max_drift_ppm {
            return Err(AggregateClockError::DriftExceedsMaxLimit {
                uid: dev.uid.clone(),
                measured_abs_ppm,
                max_ppm: spec.policy.max_drift_ppm,
            });
        }

        if !is_master && measured_abs_ppm >= spec.policy.warn_drift_ppm {
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Warning,
                sub_device_uid: Some(dev.uid.clone()),
                message_zh: format!(
                    "子设备“{}”实测时钟漂移 {} ppm 已达到告警阈值 {} ppm，请检查线缆或外部时钟锁相状态",
                    dev.uid, measured_abs_ppm, spec.policy.warn_drift_ppm
                ),
            });
        }

        let (required_drift_enabled, resolved_quality) = resolve_sub_device_drift_policy(
            dev,
            is_master,
            shares_domain,
            &spec.policy,
            &mut diagnostics,
        )?;

        if required_drift_enabled {
            drift_corrected_count += 1;
        }

        let estimated_src_latency = resolved_quality
            .map(DriftCompensationQuality::estimated_src_latency_frames)
            .unwrap_or(0);
        let total_path_latency = dev
            .base_latency_frames()
            .saturating_add(estimated_src_latency);

        if total_path_latency > max_path_latency_frames {
            max_path_latency_frames = total_path_latency;
        }

        let one_frame_interval_ms = if is_master {
            None
        } else {
            compute_one_frame_drift_interval_ms(measured_abs_ppm, resolved_rate)
        };
        let frames_per_min_x100 = if is_master {
            0
        } else {
            compute_frames_drift_per_minute_x100(measured_abs_ppm, resolved_rate)
        };

        raw_decisions.insert(
            dev.uid.clone(),
            SubDeviceDriftDecision {
                sub_device_uid: dev.uid.clone(),
                is_master_clock: is_master,
                shares_master_clock_domain: shares_domain,
                required_drift_enabled,
                resolved_drift_quality: resolved_quality,
                estimated_src_latency_frames: estimated_src_latency,
                total_path_latency_frames: total_path_latency,
                alignment_compensation_frames: 0,
                measured_drift_ppm: dev.measured_drift_ppm,
                one_frame_drift_interval_ms: one_frame_interval_ms,
                frames_drift_per_minute_x100: frames_per_min_x100,
            },
        );
    }

    if let Some(budget_frames) = spec.policy.max_aggregate_latency_frames
        && max_path_latency_frames > budget_frames
    {
        return Err(AggregateClockError::AggregateLatencyExceedsBudget {
            computed_frames: max_path_latency_frames,
            max_frames: budget_frames,
        });
    }

    for decision in raw_decisions.values_mut() {
        decision.alignment_compensation_frames =
            max_path_latency_frames.saturating_sub(decision.total_path_latency_frames);
    }

    let max_path_latency_micros = frames_to_micros(max_path_latency_frames, resolved_rate)?;
    let fingerprint = compute_plan_fingerprint(
        &spec.aggregate_uid,
        &master_dev.uid,
        resolved_rate,
        &raw_decisions,
    );

    Ok(ResolvedAggregateClockPlan {
        aggregate_uid: spec.aggregate_uid.clone(),
        master_clock_uid: master_dev.uid.clone(),
        resolved_sample_rate_hz: resolved_rate,
        common_supported_rates_hz: common_rates,
        retune_actions,
        drift_decisions: raw_decisions,
        max_path_latency_frames,
        max_path_latency_micros,
        active_sub_device_count: active_devices.len(),
        drift_corrected_sub_device_count: drift_corrected_count,
        diagnostics,
        plan_fingerprint_fnv1a64: fingerprint,
    })
}

pub fn evaluate_runtime_clock_health(
    plan: &ResolvedAggregateClockPlan,
    policy: &AggregateClockPolicy,
    samples: &[RuntimeClockDriftSample],
) -> Result<RuntimeClockHealthReport, AggregateClockError> {
    validate_drift_thresholds(policy.warn_drift_ppm, policy.max_drift_ppm)?;
    if samples.is_empty() {
        return Err(AggregateClockError::InvalidRuntimeWindow { min_samples: 1 });
    }

    let mut level = RuntimeClockHealthLevel::Healthy;
    let mut action = RuntimeClockAction::KeepRunning;
    let mut peak_abs_drift_ppm = 0u32;
    let mut total_src_glitches = 0u64;
    let mut affected = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let mut master_lost = false;
    let mut rate_mutated = false;
    let mut drift_over_max = false;
    let mut drift_over_warn = false;

    for sample in samples {
        let abs_ppm = sample.measured_drift_ppm.unsigned_abs();
        if abs_ppm > peak_abs_drift_ppm {
            peak_abs_drift_ppm = abs_ppm;
        }
        let sample_glitches = u64::from(sample.src_buffer_underrun_count)
            .saturating_add(u64::from(sample.src_buffer_overrun_count));
        total_src_glitches = total_src_glitches.saturating_add(sample_glitches);

        if sample.master_disconnected && sample.sub_device_uid == plan.master_clock_uid {
            master_lost = true;
            affected.insert(sample.sub_device_uid.clone());
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Error,
                sub_device_uid: Some(sample.sub_device_uid.clone()),
                message_zh: format!(
                    "时间戳 {} ms 检测到主时钟子设备“{}”断开连接，需要立即重新选举主时钟",
                    sample.timestamp_ms, sample.sub_device_uid
                ),
            });
        }

        if sample.sample_rate_changed {
            rate_mutated = true;
            affected.insert(sample.sub_device_uid.clone());
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Error,
                sub_device_uid: Some(sample.sub_device_uid.clone()),
                message_zh: format!(
                    "时间戳 {} ms 检测到子设备“{}”标称采样率发生外部突变，需要重建聚合设备时钟状态",
                    sample.timestamp_ms, sample.sub_device_uid
                ),
            });
        }

        if abs_ppm > policy.max_drift_ppm {
            drift_over_max = true;
            affected.insert(sample.sub_device_uid.clone());
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Error,
                sub_device_uid: Some(sample.sub_device_uid.clone()),
                message_zh: format!(
                    "时间戳 {} ms 子设备“{}”实时漂移 {} ppm 超出硬上限 {} ppm",
                    sample.timestamp_ms, sample.sub_device_uid, abs_ppm, policy.max_drift_ppm
                ),
            });
        } else if abs_ppm >= policy.warn_drift_ppm {
            drift_over_warn = true;
            affected.insert(sample.sub_device_uid.clone());
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Warning,
                sub_device_uid: Some(sample.sub_device_uid.clone()),
                message_zh: format!(
                    "时间戳 {} ms 子设备“{}”实时漂移 {} ppm 达到告警阈值 {} ppm",
                    sample.timestamp_ms, sample.sub_device_uid, abs_ppm, policy.warn_drift_ppm
                ),
            });
        }

        if sample_glitches > 0 {
            affected.insert(sample.sub_device_uid.clone());
            diagnostics.push(AggregateDiagnostic {
                severity: DiagnosticSeverity::Warning,
                sub_device_uid: Some(sample.sub_device_uid.clone()),
                message_zh: format!(
                    "时间戳 {} ms 子设备“{}”漂移重采样缓冲发生 {} 次异常（欠载 {} / 溢出 {}）",
                    sample.timestamp_ms,
                    sample.sub_device_uid,
                    sample_glitches,
                    sample.src_buffer_underrun_count,
                    sample.src_buffer_overrun_count
                ),
            });
        }
    }

    if master_lost {
        level = RuntimeClockHealthLevel::Critical;
        action = if plan.active_sub_device_count > 1 {
            RuntimeClockAction::ReElectMasterClock
        } else {
            RuntimeClockAction::StopStream
        };
    } else if rate_mutated || drift_over_max {
        level = RuntimeClockHealthLevel::Critical;
        action = RuntimeClockAction::RebuildAggregateDevice;
    } else if total_src_glitches > 0 || drift_over_warn {
        level = RuntimeClockHealthLevel::Warning;
        action = RuntimeClockAction::IncreaseDriftQuality;
    }

    Ok(RuntimeClockHealthReport {
        level,
        recommended_action: action,
        peak_abs_drift_ppm,
        total_src_glitches,
        affected_sub_devices: affected,
        diagnostics,
    })
}

#[derive(Debug, Clone, Default)]
pub struct CoreAudioAggregateSpecRegistry {
    specs: BTreeMap<String, AggregateDeviceSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AggregatePoolAudit {
    pub total_aggregates: usize,
    pub valid_aggregates: usize,
    pub invalid_aggregates: BTreeMap<String, String>,
    pub shared_sub_device_uids: BTreeSet<String>,
}

impl CoreAudioAggregateSpecRegistry {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: AggregateDeviceSpec) -> Result<(), AggregateClockError> {
        let uid = spec.aggregate_uid.clone();
        if uid.trim().is_empty() || uid != uid.trim() {
            return Err(AggregateClockError::EmptyAggregateUid);
        }
        if self.specs.contains_key(&uid) {
            return Err(AggregateClockError::DuplicateRegistryEntry { aggregate_uid: uid });
        }
        self.specs.insert(uid, spec);
        Ok(())
    }

    pub fn get(&self, aggregate_uid: &str) -> Option<&AggregateDeviceSpec> {
        self.specs.get(aggregate_uid)
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn audit_pool(&self) -> AggregatePoolAudit {
        let mut valid_aggregates = 0usize;
        let mut invalid_aggregates = BTreeMap::new();
        let mut seen_sub_devices = BTreeSet::new();
        let mut shared_sub_device_uids = BTreeSet::new();

        for (uid, spec) in &self.specs {
            for dev in &spec.sub_devices {
                if !seen_sub_devices.insert(dev.uid.clone()) {
                    shared_sub_device_uids.insert(dev.uid.clone());
                }
            }
            match validate_and_resolve_aggregate_clock(spec) {
                Ok(_) => valid_aggregates += 1,
                Err(err) => {
                    invalid_aggregates.insert(uid.clone(), err.message_zh());
                }
            }
        }

        AggregatePoolAudit {
            total_aggregates: self.specs.len(),
            valid_aggregates,
            invalid_aggregates,
            shared_sub_device_uids,
        }
    }
}

fn is_valid_sample_rate(rate_hz: u32) -> bool {
    (8_000..=768_000).contains(&rate_hz)
}

fn validate_drift_thresholds(warn_ppm: u32, max_ppm: u32) -> Result<(), AggregateClockError> {
    if warn_ppm == 0 || max_ppm == 0 || warn_ppm >= max_ppm {
        return Err(AggregateClockError::InvalidDriftThresholds { warn_ppm, max_ppm });
    }
    Ok(())
}

fn validate_spec_basics(spec: &AggregateDeviceSpec) -> Result<(), AggregateClockError> {
    if spec.aggregate_uid.trim().is_empty() || spec.aggregate_uid != spec.aggregate_uid.trim() {
        return Err(AggregateClockError::EmptyAggregateUid);
    }
    if spec.display_name.trim().is_empty() {
        return Err(AggregateClockError::EmptyAggregateName);
    }
    if spec.is_stacked_aggregate && !spec.policy.allow_stacked_aggregate {
        return Err(AggregateClockError::StackedAggregateNotAllowed {
            aggregate_uid: spec.aggregate_uid.clone(),
        });
    }
    if spec.sub_devices.is_empty() {
        return Err(AggregateClockError::TooFewSubDevices { found: 0 });
    }
    if !is_valid_sample_rate(spec.policy.target_sample_rate_hz) {
        return Err(AggregateClockError::InvalidSampleRate {
            uid: None,
            rate_hz: spec.policy.target_sample_rate_hz,
        });
    }
    validate_drift_thresholds(spec.policy.warn_drift_ppm, spec.policy.max_drift_ppm)?;

    let mut seen_uids = BTreeSet::new();
    for (idx, dev) in spec.sub_devices.iter().enumerate() {
        if dev.uid.trim().is_empty() || dev.uid != dev.uid.trim() {
            return Err(AggregateClockError::InvalidSubDeviceUid { index: idx });
        }
        if !seen_uids.insert(dev.uid.clone()) {
            return Err(AggregateClockError::DuplicateSubDeviceUid {
                uid: dev.uid.clone(),
            });
        }
        if dev.display_name.trim().is_empty() {
            return Err(AggregateClockError::EmptySubDeviceName {
                uid: dev.uid.clone(),
            });
        }
        if dev.total_channel_count() == 0 {
            return Err(AggregateClockError::SubDeviceZeroChannels {
                uid: dev.uid.clone(),
            });
        }
        if !is_valid_sample_rate(dev.nominal_sample_rate_hz) {
            return Err(AggregateClockError::InvalidSampleRate {
                uid: Some(dev.uid.clone()),
                rate_hz: dev.nominal_sample_rate_hz,
            });
        }
        if dev.supported_sample_rates_hz.is_empty() {
            return Err(AggregateClockError::EmptySupportedSampleRates {
                uid: dev.uid.clone(),
            });
        }
        for &rate in &dev.supported_sample_rates_hz {
            if !is_valid_sample_rate(rate) {
                return Err(AggregateClockError::InvalidSampleRate {
                    uid: Some(dev.uid.clone()),
                    rate_hz: rate,
                });
            }
        }
        if !(16..=8192).contains(&dev.io_buffer_frames) {
            return Err(AggregateClockError::InvalidBufferFrames {
                uid: dev.uid.clone(),
                frames: dev.io_buffer_frames,
            });
        }
    }

    Ok(())
}

fn compute_common_supported_rates(active_devices: &[&CoreAudioSubDevice]) -> BTreeSet<u32> {
    let mut iter = active_devices.iter();
    let Some(first) = iter.next() else {
        return BTreeSet::new();
    };
    let mut common = first.supported_sample_rates_hz.clone();
    for dev in iter {
        common.retain(|rate| dev.supported_sample_rates_hz.contains(rate));
    }
    common
}

fn resolve_target_sample_rate(
    target_hz: u32,
    sync_policy: SampleRateSyncPolicy,
    active_devices: &[&CoreAudioSubDevice],
    common_rates: &BTreeSet<u32>,
    diagnostics: &mut Vec<AggregateDiagnostic>,
) -> Result<u32, AggregateClockError> {
    if common_rates.contains(&target_hz) {
        return Ok(target_hz);
    }

    match sync_policy {
        SampleRateSyncPolicy::StrictExactMatch | SampleRateSyncPolicy::AutoRetuneIfSupported => {
            for dev in active_devices {
                if !dev.supports_sample_rate(target_hz) {
                    return Err(AggregateClockError::SampleRateUnsupported {
                        uid: dev.uid.clone(),
                        target_hz,
                    });
                }
            }
            Err(AggregateClockError::NoCommonSampleRate { target_hz })
        }
        SampleRateSyncPolicy::FallbackToCommonRate => {
            if common_rates.is_empty() {
                return Err(AggregateClockError::NoCommonSampleRate { target_hz });
            }
            let chosen = common_rates
                .range(target_hz..)
                .next()
                .copied()
                .or_else(|| common_rates.range(..target_hz).next_back().copied());
            match chosen {
                Some(fallback_hz) => {
                    diagnostics.push(AggregateDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        sub_device_uid: None,
                        message_zh: format!(
                            "目标采样率 {} Hz 不在所有活跃子设备的公共支持集合中，已回退至公共采样率 {} Hz",
                            target_hz, fallback_hz
                        ),
                    });
                    Ok(fallback_hz)
                }
                None => Err(AggregateClockError::NoCommonSampleRate { target_hz }),
            }
        }
    }
}

fn select_master_clock<'a>(
    spec: &'a AggregateDeviceSpec,
    active_devices: &[&'a CoreAudioSubDevice],
    diagnostics: &mut Vec<AggregateDiagnostic>,
) -> Result<&'a CoreAudioSubDevice, AggregateClockError> {
    let selected = match &spec.policy.master_selection {
        MasterClockSelectionPolicy::ExplicitUid(target_uid) => {
            let found = spec.sub_devices.iter().find(|dev| dev.uid == *target_uid);
            match found {
                None => {
                    return Err(AggregateClockError::ExplicitMasterNotFound {
                        uid: target_uid.clone(),
                    });
                }
                Some(dev) if !dev.is_active => {
                    return Err(AggregateClockError::ExplicitMasterInactive {
                        uid: target_uid.clone(),
                    });
                }
                Some(dev) => dev,
            }
        }
        MasterClockSelectionPolicy::FirstActiveSubDevice => {
            let Some(first) = active_devices.first().copied() else {
                return Err(AggregateClockError::NoActiveSubDevices);
            };
            first
        }
        MasterClockSelectionPolicy::PreferExternalHardwareSync => {
            let mut best = active_devices[0];
            for &candidate in &active_devices[1..] {
                if compare_external_sync_candidate(
                    candidate,
                    best,
                    spec.policy.allow_bluetooth_master,
                )
                .is_gt()
                {
                    best = candidate;
                }
            }
            best
        }
        MasterClockSelectionPolicy::LowestMeasuredLatency => {
            let mut best = active_devices[0];
            for &candidate in &active_devices[1..] {
                if compare_lowest_latency_candidate(
                    candidate,
                    best,
                    spec.policy.allow_bluetooth_master,
                )
                .is_gt()
                {
                    best = candidate;
                }
            }
            best
        }
    };

    if selected.transport == CoreAudioTransportKind::Bluetooth
        && !spec.policy.allow_bluetooth_master
    {
        return Err(AggregateClockError::BluetoothMasterDisallowed {
            uid: selected.uid.clone(),
        });
    }

    if selected.clock_source.is_external_sync() && !selected.hardware_clock_locked {
        diagnostics.push(AggregateDiagnostic {
            severity: DiagnosticSeverity::Warning,
            sub_device_uid: Some(selected.uid.clone()),
            message_zh: format!(
                "主时钟子设备“{}”声明使用外部时钟源但当前未检测到硬件锁相，运行时可能退化为内部晶振",
                selected.uid
            ),
        });
    }

    Ok(selected)
}

fn compare_external_sync_candidate(
    lhs: &CoreAudioSubDevice,
    rhs: &CoreAudioSubDevice,
    allow_bluetooth: bool,
) -> core::cmp::Ordering {
    let lhs_allowed = allow_bluetooth || lhs.transport != CoreAudioTransportKind::Bluetooth;
    let rhs_allowed = allow_bluetooth || rhs.transport != CoreAudioTransportKind::Bluetooth;
    let lhs_key = (
        lhs_allowed,
        lhs.hardware_clock_locked && lhs.clock_source.is_external_sync(),
        lhs.clock_source.priority_rank(),
        lhs.transport.clock_stability_rank(),
        core::cmp::Reverse(lhs.base_latency_frames()),
        core::cmp::Reverse(lhs.uid.as_str()),
    );
    let rhs_key = (
        rhs_allowed,
        rhs.hardware_clock_locked && rhs.clock_source.is_external_sync(),
        rhs.clock_source.priority_rank(),
        rhs.transport.clock_stability_rank(),
        core::cmp::Reverse(rhs.base_latency_frames()),
        core::cmp::Reverse(rhs.uid.as_str()),
    );
    lhs_key.cmp(&rhs_key)
}

fn compare_lowest_latency_candidate(
    lhs: &CoreAudioSubDevice,
    rhs: &CoreAudioSubDevice,
    allow_bluetooth: bool,
) -> core::cmp::Ordering {
    let lhs_allowed = allow_bluetooth || lhs.transport != CoreAudioTransportKind::Bluetooth;
    let rhs_allowed = allow_bluetooth || rhs.transport != CoreAudioTransportKind::Bluetooth;
    let lhs_key = (
        lhs_allowed,
        !lhs.transport.is_unreliable_master(),
        core::cmp::Reverse(lhs.base_latency_frames()),
        lhs.clock_source.priority_rank(),
        lhs.transport.clock_stability_rank(),
        core::cmp::Reverse(lhs.uid.as_str()),
    );
    let rhs_key = (
        rhs_allowed,
        !rhs.transport.is_unreliable_master(),
        core::cmp::Reverse(rhs.base_latency_frames()),
        rhs.clock_source.priority_rank(),
        rhs.transport.clock_stability_rank(),
        core::cmp::Reverse(rhs.uid.as_str()),
    );
    lhs_key.cmp(&rhs_key)
}

fn resolve_sub_device_drift_policy(
    dev: &CoreAudioSubDevice,
    is_master: bool,
    shares_domain: bool,
    policy: &AggregateClockPolicy,
    diagnostics: &mut Vec<AggregateDiagnostic>,
) -> Result<(bool, Option<DriftCompensationQuality>), AggregateClockError> {
    if is_master {
        if dev.drift_compensation_enabled {
            match policy.drift_mode {
                DriftEnforcementMode::StrictValidate => {
                    return Err(AggregateClockError::MasterDriftCompensationForbidden {
                        uid: dev.uid.clone(),
                    });
                }
                DriftEnforcementMode::AutoNormalize => {
                    diagnostics.push(AggregateDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        sub_device_uid: Some(dev.uid.clone()),
                        message_zh: format!(
                            "主时钟子设备“{}”原配置开启了漂移校正，已按规范自动关闭以避免自参考重采样",
                            dev.uid
                        ),
                    });
                }
            }
        }
        return Ok((false, None));
    }

    if shares_domain {
        if dev.drift_compensation_enabled {
            match policy.drift_mode {
                DriftEnforcementMode::StrictValidate => {
                    return Err(AggregateClockError::RedundantDriftCompensationStrict {
                        uid: dev.uid.clone(),
                        clock_domain_id: dev.clock_domain_id,
                    });
                }
                DriftEnforcementMode::AutoNormalize => {
                    diagnostics.push(AggregateDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        sub_device_uid: Some(dev.uid.clone()),
                        message_zh: format!(
                            "子设备“{}”与主时钟共享硬件锁相时钟域 #{}，已自动关闭冗余软件漂移校正",
                            dev.uid, dev.clock_domain_id
                        ),
                    });
                }
            }
        }
        return Ok((false, None));
    }

    let min_quality = policy.drift_quality_profile.minimum_acceptable_quality();
    let rec_quality = policy.drift_quality_profile.recommended_quality();

    match policy.drift_mode {
        DriftEnforcementMode::StrictValidate => {
            if !dev.drift_compensation_enabled {
                return Err(AggregateClockError::MissingDriftCompensationStrict {
                    uid: dev.uid.clone(),
                });
            }
            if dev.drift_compensation_quality < min_quality {
                return Err(AggregateClockError::DriftQualityBelowProfileStrict {
                    uid: dev.uid.clone(),
                    current: dev.drift_compensation_quality,
                    minimum: min_quality,
                });
            }
            Ok((true, Some(dev.drift_compensation_quality)))
        }
        DriftEnforcementMode::AutoNormalize => {
            if !dev.drift_compensation_enabled {
                diagnostics.push(AggregateDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    sub_device_uid: Some(dev.uid.clone()),
                    message_zh: format!(
                        "子设备“{}”处于独立时钟域，已自动启用漂移校正并配置为推荐质量档位 {}",
                        dev.uid,
                        rec_quality.coreaudio_quality_value()
                    ),
                });
                return Ok((true, Some(rec_quality)));
            }
            let effective_quality = if dev.drift_compensation_quality < min_quality {
                diagnostics.push(AggregateDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    sub_device_uid: Some(dev.uid.clone()),
                    message_zh: format!(
                        "子设备“{}”的漂移校正质量档位 {} 低于当前策略下限，已自动提升至 {}",
                        dev.uid,
                        dev.drift_compensation_quality.coreaudio_quality_value(),
                        rec_quality.coreaudio_quality_value()
                    ),
                });
                rec_quality
            } else {
                dev.drift_compensation_quality
            };
            Ok((true, Some(effective_quality)))
        }
    }
}

fn compute_plan_fingerprint(
    aggregate_uid: &str,
    master_uid: &str,
    sample_rate_hz: u32,
    decisions: &BTreeMap<String, SubDeviceDriftDecision>,
) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    fnv1a64_update(&mut hash, aggregate_uid.as_bytes());
    fnv1a64_update(&mut hash, b"|");
    fnv1a64_update(&mut hash, master_uid.as_bytes());
    fnv1a64_update(&mut hash, b"|");
    fnv1a64_update(&mut hash, &sample_rate_hz.to_le_bytes());

    for (uid, decision) in decisions {
        fnv1a64_update(&mut hash, b";");
        fnv1a64_update(&mut hash, uid.as_bytes());
        fnv1a64_update(&mut hash, &[u8::from(decision.is_master_clock)]);
        fnv1a64_update(&mut hash, &[u8::from(decision.required_drift_enabled)]);
        let quality_val = decision
            .resolved_drift_quality
            .map(DriftCompensationQuality::coreaudio_quality_value)
            .unwrap_or(0);
        fnv1a64_update(&mut hash, &quality_val.to_le_bytes());
        fnv1a64_update(
            &mut hash,
            &decision.alignment_compensation_frames.to_le_bytes(),
        );
    }

    hash
}

fn fnv1a64_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

#[cfg(test)]
mod tests;
