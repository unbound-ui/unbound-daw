use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OsPlatform {
    Windows,
    MacOs,
    Linux,
}

impl OsPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioDriverBackend {
    Asio,
    WasapiExclusive,
    WasapiShared,
    CoreAudio,
    Jack,
    PipeWire,
    AlsaDirect,
}

impl AudioDriverBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Asio => "asio",
            Self::WasapiExclusive => "wasapi_exclusive",
            Self::WasapiShared => "wasapi_shared",
            Self::CoreAudio => "core_audio",
            Self::Jack => "jack",
            Self::PipeWire => "pipewire",
            Self::AlsaDirect => "alsa_direct",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Asio => "ASIO",
            Self::WasapiExclusive => "WASAPI 独占",
            Self::WasapiShared => "WASAPI 共享",
            Self::CoreAudio => "CoreAudio",
            Self::Jack => "JACK",
            Self::PipeWire => "PipeWire",
            Self::AlsaDirect => "ALSA 直连",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriverClockMode {
    Internal,
    ExternalWordClock,
    ExternalSpdif,
    ExternalAdat,
    NetworkPtp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BufferTier {
    UltraLow,
    Low,
    Balanced,
    Safe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatibilityStatus {
    Certified,
    Degraded,
    Unsupported,
    Blocked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DriverMatrixError {
    EmptyProfileId,
    EmptyDeviceName,
    InvalidSampleRate {
        hz: u32,
    },
    InvalidBufferFrames {
        frames: u32,
    },
    InvalidChannelCount {
        input: u16,
        output: u16,
    },
    InvalidBufferRange {
        min_frames: u32,
        max_frames: u32,
    },
    InvalidLatencyMeasurement {
        round_trip_us: f64,
    },
    InvalidBudgetLimit {
        max_round_trip_us: f64,
    },
    DuplicateEntryKey {
        key: String,
    },
    EmptyProfiles,
    EmptyBudgets,
    UnsupportedBackendForOs {
        os: OsPlatform,
        backend: AudioDriverBackend,
    },
}

impl Display for DriverMatrixError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProfileId => write!(f, "驱动配置标识不能为空"),
            Self::EmptyDeviceName => write!(f, "音频设备名称不能为空"),
            Self::InvalidSampleRate { hz } => {
                write!(f, "不支持的采样率：{hz} Hz")
            }
            Self::InvalidBufferFrames { frames } => {
                write!(
                    f,
                    "非法的缓冲帧数：{frames}（须为 32 到 4096 之间的 2 的幂）"
                )
            }
            Self::InvalidChannelCount { input, output } => {
                write!(
                    f,
                    "非法的通道数量：输入 {input}，输出 {output}（至少需提供 1 个输出通道）"
                )
            }
            Self::InvalidBufferRange {
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "非法的缓冲范围：最小 {min_frames} 帧，最大 {max_frames} 帧"
                )
            }
            Self::InvalidLatencyMeasurement { round_trip_us } => {
                write!(f, "非法的实测往返延迟：{round_trip_us} 微秒")
            }
            Self::InvalidBudgetLimit { max_round_trip_us } => {
                write!(f, "非法的往返延迟预算上限：{max_round_trip_us} 微秒")
            }
            Self::DuplicateEntryKey { key } => {
                write!(f, "检测到重复的驱动矩阵条目键：{key}")
            }
            Self::EmptyProfiles => write!(f, "驱动能力配置列表不能为空"),
            Self::EmptyBudgets => write!(f, "实时性能预算列表不能为空"),
            Self::UnsupportedBackendForOs { os, backend } => {
                write!(
                    f,
                    "平台 {} 不支持音频驱动后端 {}",
                    os.display_name(),
                    backend.display_name()
                )
            }
        }
    }
}

impl Error for DriverMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DriverCapabilityProfile {
    pub profile_id: String,
    pub os: OsPlatform,
    pub backend: AudioDriverBackend,
    pub device_name: String,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub supported_sample_rates_hz: Vec<u32>,
    pub max_input_channels: u16,
    pub max_output_channels: u16,
    pub supports_exclusive_mode: bool,
    pub supports_hot_plug_recovery: bool,
    pub supports_hardware_monitoring: bool,
    pub supports_bit_perfect_output: bool,
    pub supported_clock_modes: Vec<DriverClockMode>,
    pub measured_round_trip_us: f64,
    pub measured_xrun_count: u32,
    pub measured_nan_inf_count: u32,
    pub measured_alloc_calls: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RtMatrixBudget {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub max_round_trip_us: f64,
    pub max_xrun_count: u32,
    pub require_zero_alloc: bool,
    pub require_hot_plug_recovery: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: String,
    pub severity: AuditSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriverMatrixEntryResult {
    pub profile_id: String,
    pub os: OsPlatform,
    pub backend: AudioDriverBackend,
    pub device_name: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub buffer_tier: BufferTier,
    pub theoretical_cycle_us: f64,
    pub round_trip_overhead_ratio: f64,
    pub status: CompatibilityStatus,
    pub findings: Vec<AuditFinding>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriverMatrixAuditReport {
    pub entries: Vec<DriverMatrixEntryResult>,
    pub certified_count: usize,
    pub degraded_count: usize,
    pub unsupported_count: usize,
    pub blocked_count: usize,
    pub os_coverage: BTreeMap<String, usize>,
    pub backend_coverage: BTreeMap<String, usize>,
    pub gate_passed: bool,
    pub summary_digest: String,
}

pub fn is_backend_native_for_os(os: OsPlatform, backend: AudioDriverBackend) -> bool {
    match os {
        OsPlatform::Windows => matches!(
            backend,
            AudioDriverBackend::Asio
                | AudioDriverBackend::WasapiExclusive
                | AudioDriverBackend::WasapiShared
        ),
        OsPlatform::MacOs => matches!(backend, AudioDriverBackend::CoreAudio),
        OsPlatform::Linux => matches!(
            backend,
            AudioDriverBackend::Jack
                | AudioDriverBackend::PipeWire
                | AudioDriverBackend::AlsaDirect
        ),
    }
}

pub fn is_valid_sample_rate(hz: u32) -> bool {
    matches!(hz, 44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000)
}

pub fn is_power_of_two_buffer(frames: u32) -> bool {
    (32..=4096).contains(&frames) && frames.is_power_of_two()
}

pub fn classify_buffer_tier(frames: u32) -> BufferTier {
    if frames <= 64 {
        BufferTier::UltraLow
    } else if frames <= 128 {
        BufferTier::Low
    } else if frames <= 256 {
        BufferTier::Balanced
    } else {
        BufferTier::Safe
    }
}

pub fn theoretical_cycle_us(
    sample_rate_hz: u32,
    buffer_frames: u32,
) -> Result<f64, DriverMatrixError> {
    if !is_valid_sample_rate(sample_rate_hz) {
        return Err(DriverMatrixError::InvalidSampleRate { hz: sample_rate_hz });
    }
    if !is_power_of_two_buffer(buffer_frames) {
        return Err(DriverMatrixError::InvalidBufferFrames {
            frames: buffer_frames,
        });
    }
    Ok(f64::from(buffer_frames) * 1_000_000.0 / f64::from(sample_rate_hz))
}

pub fn validate_driver_profile(profile: &DriverCapabilityProfile) -> Result<(), DriverMatrixError> {
    if profile.profile_id.trim().is_empty() {
        return Err(DriverMatrixError::EmptyProfileId);
    }
    if profile.device_name.trim().is_empty() {
        return Err(DriverMatrixError::EmptyDeviceName);
    }
    if !is_backend_native_for_os(profile.os, profile.backend) {
        return Err(DriverMatrixError::UnsupportedBackendForOs {
            os: profile.os,
            backend: profile.backend,
        });
    }
    if !is_power_of_two_buffer(profile.min_buffer_frames) {
        return Err(DriverMatrixError::InvalidBufferFrames {
            frames: profile.min_buffer_frames,
        });
    }
    if !is_power_of_two_buffer(profile.max_buffer_frames)
        || profile.min_buffer_frames > profile.max_buffer_frames
    {
        return Err(DriverMatrixError::InvalidBufferRange {
            min_frames: profile.min_buffer_frames,
            max_frames: profile.max_buffer_frames,
        });
    }
    if profile.max_output_channels == 0 {
        return Err(DriverMatrixError::InvalidChannelCount {
            input: profile.max_input_channels,
            output: profile.max_output_channels,
        });
    }
    for &rate in &profile.supported_sample_rates_hz {
        if !is_valid_sample_rate(rate) {
            return Err(DriverMatrixError::InvalidSampleRate { hz: rate });
        }
    }
    if !profile.measured_round_trip_us.is_finite() || profile.measured_round_trip_us < 0.0 {
        return Err(DriverMatrixError::InvalidLatencyMeasurement {
            round_trip_us: profile.measured_round_trip_us,
        });
    }
    Ok(())
}

pub fn validate_rt_budget(budget: &RtMatrixBudget) -> Result<(), DriverMatrixError> {
    if !is_valid_sample_rate(budget.sample_rate_hz) {
        return Err(DriverMatrixError::InvalidSampleRate {
            hz: budget.sample_rate_hz,
        });
    }
    if !is_power_of_two_buffer(budget.buffer_frames) {
        return Err(DriverMatrixError::InvalidBufferFrames {
            frames: budget.buffer_frames,
        });
    }
    if !budget.max_round_trip_us.is_finite() || budget.max_round_trip_us <= 0.0 {
        return Err(DriverMatrixError::InvalidBudgetLimit {
            max_round_trip_us: budget.max_round_trip_us,
        });
    }
    Ok(())
}

pub fn audit_driver_entry(
    profile: &DriverCapabilityProfile,
    budget: &RtMatrixBudget,
) -> Result<DriverMatrixEntryResult, DriverMatrixError> {
    validate_driver_profile(profile)?;
    validate_rt_budget(budget)?;

    let cycle_us = theoretical_cycle_us(budget.sample_rate_hz, budget.buffer_frames)?;
    let overhead_ratio = profile.measured_round_trip_us / cycle_us;
    let buffer_tier = classify_buffer_tier(budget.buffer_frames);
    let mut findings = Vec::new();
    let mut has_unsupported = false;
    let mut has_blocked = false;
    let mut has_warning = false;

    if !profile
        .supported_sample_rates_hz
        .contains(&budget.sample_rate_hz)
    {
        has_unsupported = true;
        findings.push(AuditFinding {
            code: "SAMPLE_RATE_UNSUPPORTED".to_owned(),
            severity: AuditSeverity::Critical,
            message: format!(
                "驱动 {} 不支持目标采样率 {} Hz",
                profile.device_name, budget.sample_rate_hz
            ),
        });
    }

    if budget.buffer_frames < profile.min_buffer_frames
        || budget.buffer_frames > profile.max_buffer_frames
    {
        has_unsupported = true;
        findings.push(AuditFinding {
            code: "BUFFER_SIZE_OUT_OF_RANGE".to_owned(),
            severity: AuditSeverity::Critical,
            message: format!(
                "缓冲帧数 {} 超出设备支持范围 {}..={}",
                budget.buffer_frames, profile.min_buffer_frames, profile.max_buffer_frames
            ),
        });
    }

    if budget.require_zero_alloc && profile.measured_alloc_calls > 0 {
        has_blocked = true;
        findings.push(AuditFinding {
            code: "RT_ALLOC_VIOLATION".to_owned(),
            severity: AuditSeverity::Critical,
            message: format!(
                "音频回调线程发生 {} 次堆分配，违反零分配红线",
                profile.measured_alloc_calls
            ),
        });
    }

    if profile.measured_nan_inf_count > 0 {
        has_blocked = true;
        findings.push(AuditFinding {
            code: "NUMERIC_NAN_INF_DETECTED".to_owned(),
            severity: AuditSeverity::Critical,
            message: format!(
                "检测到 {} 个 NaN 或无穷大异常采样点",
                profile.measured_nan_inf_count
            ),
        });
    }

    if profile.measured_xrun_count > budget.max_xrun_count {
        has_blocked = true;
        findings.push(AuditFinding {
            code: "XRUN_BUDGET_EXCEEDED".to_owned(),
            severity: AuditSeverity::Critical,
            message: format!(
                "实测 XRun 次数 {} 超过上限 {}",
                profile.measured_xrun_count, budget.max_xrun_count
            ),
        });
    }

    if profile.measured_round_trip_us > budget.max_round_trip_us {
        has_warning = true;
        findings.push(AuditFinding {
            code: "LATENCY_BUDGET_EXCEEDED".to_owned(),
            severity: AuditSeverity::Warning,
            message: format!(
                "实测往返延迟 {:.1} 微秒超过预算上限 {:.1} 微秒",
                profile.measured_round_trip_us, budget.max_round_trip_us
            ),
        });
    }

    if budget.require_hot_plug_recovery && !profile.supports_hot_plug_recovery {
        has_warning = true;
        findings.push(AuditFinding {
            code: "HOT_PLUG_RECOVERY_MISSING".to_owned(),
            severity: AuditSeverity::Warning,
            message: "驱动未声明支持热拔出安全恢复与 AllNotesOff 回退".to_owned(),
        });
    }

    if !profile.supports_exclusive_mode
        && matches!(profile.backend, AudioDriverBackend::WasapiShared)
    {
        has_warning = true;
        findings.push(AuditFinding {
            code: "SHARED_MODE_ONLY".to_owned(),
            severity: AuditSeverity::Warning,
            message: "当前仅支持共享模式，可能引入额外系统混音器延迟".to_owned(),
        });
    }

    let status = if has_blocked {
        CompatibilityStatus::Blocked
    } else if has_unsupported {
        CompatibilityStatus::Unsupported
    } else if has_warning {
        CompatibilityStatus::Degraded
    } else {
        CompatibilityStatus::Certified
    };

    Ok(DriverMatrixEntryResult {
        profile_id: profile.profile_id.clone(),
        os: profile.os,
        backend: profile.backend,
        device_name: profile.device_name.clone(),
        sample_rate_hz: budget.sample_rate_hz,
        buffer_frames: budget.buffer_frames,
        buffer_tier,
        theoretical_cycle_us: cycle_us,
        round_trip_overhead_ratio: overhead_ratio,
        status,
        findings,
    })
}

pub fn audit_driver_matrix(
    profiles: &[DriverCapabilityProfile],
    budgets: &[RtMatrixBudget],
) -> Result<DriverMatrixAuditReport, DriverMatrixError> {
    if profiles.is_empty() {
        return Err(DriverMatrixError::EmptyProfiles);
    }
    if budgets.is_empty() {
        return Err(DriverMatrixError::EmptyBudgets);
    }

    let mut seen_keys = BTreeSet::new();
    let mut entries = Vec::with_capacity(profiles.len() * budgets.len());
    let mut os_coverage: BTreeMap<String, usize> = BTreeMap::new();
    let mut backend_coverage: BTreeMap<String, usize> = BTreeMap::new();

    let mut certified_count = 0usize;
    let mut degraded_count = 0usize;
    let mut unsupported_count = 0usize;
    let mut blocked_count = 0usize;

    for profile in profiles {
        validate_driver_profile(profile)?;
        let os_key = profile.os.as_str().to_owned();
        let backend_key = profile.backend.as_str().to_owned();
        *os_coverage.entry(os_key).or_insert(0) += 1;
        *backend_coverage.entry(backend_key).or_insert(0) += 1;

        for budget in budgets {
            let key = format!(
                "{}|{}|{}",
                profile.profile_id, budget.sample_rate_hz, budget.buffer_frames
            );
            if !seen_keys.insert(key.clone()) {
                return Err(DriverMatrixError::DuplicateEntryKey { key });
            }
            let entry = audit_driver_entry(profile, budget)?;
            match entry.status {
                CompatibilityStatus::Certified => certified_count += 1,
                CompatibilityStatus::Degraded => degraded_count += 1,
                CompatibilityStatus::Unsupported => unsupported_count += 1,
                CompatibilityStatus::Blocked => blocked_count += 1,
            }
            entries.push(entry);
        }
    }

    let gate_passed = blocked_count == 0 && certified_count > 0;
    let summary_digest = compute_deterministic_digest(&entries);

    Ok(DriverMatrixAuditReport {
        entries,
        certified_count,
        degraded_count,
        unsupported_count,
        blocked_count,
        os_coverage,
        backend_coverage,
        gate_passed,
        summary_digest,
    })
}

pub fn compute_deterministic_digest(entries: &[DriverMatrixEntryResult]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for entry in entries {
        for byte in entry.profile_id.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for byte in entry.os.as_str().as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for byte in entry.backend.as_str().as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for byte in entry.sample_rate_hz.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        for byte in entry.buffer_frames.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        let status_tag: u8 = match entry.status {
            CompatibilityStatus::Certified => 1,
            CompatibilityStatus::Degraded => 2,
            CompatibilityStatus::Unsupported => 3,
            CompatibilityStatus::Blocked => 4,
        };
        hash ^= u64::from(status_tag);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub fn default_commercial_rt_budgets() -> Vec<RtMatrixBudget> {
    vec![
        RtMatrixBudget {
            sample_rate_hz: 44_100,
            buffer_frames: 128,
            max_round_trip_us: 1_900.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
        RtMatrixBudget {
            sample_rate_hz: 48_000,
            buffer_frames: 128,
            max_round_trip_us: 1_800.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
        RtMatrixBudget {
            sample_rate_hz: 48_000,
            buffer_frames: 64,
            max_round_trip_us: 1_000.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
        RtMatrixBudget {
            sample_rate_hz: 96_000,
            buffer_frames: 256,
            max_round_trip_us: 2_200.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
        RtMatrixBudget {
            sample_rate_hz: 96_000,
            buffer_frames: 128,
            max_round_trip_us: 1_120.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
        RtMatrixBudget {
            sample_rate_hz: 96_000,
            buffer_frames: 64,
            max_round_trip_us: 580.0,
            max_xrun_count: 0,
            require_zero_alloc: true,
            require_hot_plug_recovery: true,
        },
    ]
}

pub fn default_reference_profiles() -> Vec<DriverCapabilityProfile> {
    vec![
        DriverCapabilityProfile {
            profile_id: "win-asio-pro".to_owned(),
            os: OsPlatform::Windows,
            backend: AudioDriverBackend::Asio,
            device_name: "参考 ASIO 声卡接口".to_owned(),
            min_buffer_frames: 32,
            max_buffer_frames: 2048,
            supported_sample_rates_hz: vec![44_100, 48_000, 88_200, 96_000, 192_000],
            max_input_channels: 16,
            max_output_channels: 16,
            supports_exclusive_mode: true,
            supports_hot_plug_recovery: true,
            supports_hardware_monitoring: true,
            supports_bit_perfect_output: true,
            supported_clock_modes: vec![
                DriverClockMode::Internal,
                DriverClockMode::ExternalWordClock,
                DriverClockMode::ExternalSpdif,
            ],
            measured_round_trip_us: 520.0,
            measured_xrun_count: 0,
            measured_nan_inf_count: 0,
            measured_alloc_calls: 0,
        },
        DriverCapabilityProfile {
            profile_id: "win-wasapi-excl".to_owned(),
            os: OsPlatform::Windows,
            backend: AudioDriverBackend::WasapiExclusive,
            device_name: "参考 WASAPI 独占接口".to_owned(),
            min_buffer_frames: 64,
            max_buffer_frames: 1024,
            supported_sample_rates_hz: vec![44_100, 48_000, 96_000],
            max_input_channels: 2,
            max_output_channels: 8,
            supports_exclusive_mode: true,
            supports_hot_plug_recovery: true,
            supports_hardware_monitoring: false,
            supports_bit_perfect_output: true,
            supported_clock_modes: vec![DriverClockMode::Internal],
            measured_round_trip_us: 950.0,
            measured_xrun_count: 0,
            measured_nan_inf_count: 0,
            measured_alloc_calls: 0,
        },
        DriverCapabilityProfile {
            profile_id: "macos-coreaudio".to_owned(),
            os: OsPlatform::MacOs,
            backend: AudioDriverBackend::CoreAudio,
            device_name: "参考 CoreAudio 接口".to_owned(),
            min_buffer_frames: 32,
            max_buffer_frames: 2048,
            supported_sample_rates_hz: vec![44_100, 48_000, 88_200, 96_000, 176_400, 192_000],
            max_input_channels: 32,
            max_output_channels: 32,
            supports_exclusive_mode: true,
            supports_hot_plug_recovery: true,
            supports_hardware_monitoring: true,
            supports_bit_perfect_output: true,
            supported_clock_modes: vec![
                DriverClockMode::Internal,
                DriverClockMode::ExternalWordClock,
                DriverClockMode::NetworkPtp,
            ],
            measured_round_trip_us: 480.0,
            measured_xrun_count: 0,
            measured_nan_inf_count: 0,
            measured_alloc_calls: 0,
        },
        DriverCapabilityProfile {
            profile_id: "linux-pipewire-pro".to_owned(),
            os: OsPlatform::Linux,
            backend: AudioDriverBackend::PipeWire,
            device_name: "参考 PipeWire 专业接口".to_owned(),
            min_buffer_frames: 64,
            max_buffer_frames: 1024,
            supported_sample_rates_hz: vec![44_100, 48_000, 96_000],
            max_input_channels: 8,
            max_output_channels: 8,
            supports_exclusive_mode: true,
            supports_hot_plug_recovery: true,
            supports_hardware_monitoring: true,
            supports_bit_perfect_output: false,
            supported_clock_modes: vec![DriverClockMode::Internal, DriverClockMode::NetworkPtp],
            measured_round_trip_us: 560.0,
            measured_xrun_count: 0,
            measured_nan_inf_count: 0,
            measured_alloc_calls: 0,
        },
    ]
}

pub fn format_matrix_audit_summary(report: &DriverMatrixAuditReport) -> String {
    let gate_label = if report.gate_passed {
        "通过"
    } else {
        "阻断"
    };
    format!(
        "驱动矩阵审计{}：共 {} 项（认证 {}，降级 {}，不支持 {}，阻断 {}），摘要 {}",
        gate_label,
        report.entries.len(),
        report.certified_count,
        report.degraded_count,
        report.unsupported_count,
        report.blocked_count,
        report.summary_digest
    )
}
