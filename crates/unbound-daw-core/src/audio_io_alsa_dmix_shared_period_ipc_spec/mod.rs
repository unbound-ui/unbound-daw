use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaSharedPluginKind {
    Dmix,
    Dsnoop,
}

impl AlsaSharedPluginKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Dmix => "dmix",
            Self::Dsnoop => "dsnoop",
        }
    }

    pub fn is_playback(&self) -> bool {
        matches!(self, Self::Dmix)
    }

    pub fn is_capture(&self) -> bool {
        matches!(self, Self::Dsnoop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaSampleFormat {
    S16Le,
    S24Le,
    S24_3Le,
    S32Le,
    Float32Le,
}

impl AlsaSampleFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::S16Le => "S16_LE",
            Self::S24Le => "S24_LE",
            Self::S24_3Le => "S24_3LE",
            Self::S32Le => "S32_LE",
            Self::Float32Le => "FLOAT_LE",
        }
    }

    pub fn bytes_per_sample(&self) -> u32 {
        match self {
            Self::S16Le => 2,
            Self::S24_3Le => 3,
            Self::S24Le | Self::S32Le | Self::Float32Le => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsaResamplerProfile {
    None,
    Linear,
    SpeexRate,
    SamplerateFast,
    SamplerateMedium,
    SamplerateBest,
}

impl AlsaResamplerProfile {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Linear => "linear",
            Self::SpeexRate => "speexrate",
            Self::SamplerateFast => "samplerate_linear",
            Self::SamplerateMedium => "samplerate_medium",
            Self::SamplerateBest => "samplerate_best",
        }
    }

    pub fn supports_conversion(&self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaIpcPermissionSpec {
    pub ipc_key: i32,
    pub ipc_perm_octal: u32,
    pub ipc_gid: Option<u32>,
    pub ipc_key_add_uid: bool,
    pub require_gid_for_group_access: bool,
}

impl AlsaIpcPermissionSpec {
    pub fn effective_ipc_key(&self, uid: u32) -> Result<i32, AlsaDmixSpecError> {
        if self.ipc_key <= 0 {
            return Err(AlsaDmixSpecError::InvalidIpcKey { key: self.ipc_key });
        }
        if !self.ipc_key_add_uid {
            return Ok(self.ipc_key);
        }
        let uid_i32 = i32::try_from(uid).map_err(|_| AlsaDmixSpecError::IpcKeyUidOverflow {
            base_key: self.ipc_key,
            uid,
        })?;
        self.ipc_key
            .checked_add(uid_i32)
            .ok_or(AlsaDmixSpecError::IpcKeyUidOverflow {
                base_key: self.ipc_key,
                uid,
            })
    }

    pub fn owner_bits(&self) -> u32 {
        (self.ipc_perm_octal >> 6) & 0o7
    }

    pub fn group_bits(&self) -> u32 {
        (self.ipc_perm_octal >> 3) & 0o7
    }

    pub fn other_bits(&self) -> u32 {
        self.ipc_perm_octal & 0o7
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaPeriodAlignmentSpec {
    pub period_size_frames: u32,
    pub buffer_size_frames: u32,
    pub period_time_us: Option<u32>,
    pub period_time_tolerance_us: u32,
    pub channels: u16,
    pub sample_format: AlsaSampleFormat,
    pub hw_alignment_frames: u32,
}

impl AlsaPeriodAlignmentSpec {
    pub fn period_count(&self) -> Option<u32> {
        if self.period_size_frames == 0 {
            return None;
        }
        if !self
            .buffer_size_frames
            .is_multiple_of(self.period_size_frames)
        {
            return None;
        }
        Some(self.buffer_size_frames / self.period_size_frames)
    }

    pub fn frame_bytes(&self) -> Option<u32> {
        u32::from(self.channels).checked_mul(self.sample_format.bytes_per_sample())
    }

    pub fn period_bytes(&self) -> Option<u64> {
        let fb = u64::from(self.frame_bytes()?);
        u64::from(self.period_size_frames).checked_mul(fb)
    }

    pub fn buffer_bytes(&self) -> Option<u64> {
        let fb = u64::from(self.frame_bytes()?);
        u64::from(self.buffer_size_frames).checked_mul(fb)
    }

    pub fn nominal_period_us(&self, sample_rate_hz: u32) -> Option<u32> {
        if sample_rate_hz == 0 {
            return None;
        }
        let num = u64::from(self.period_size_frames).checked_mul(1_000_000)?;
        let den = u64::from(sample_rate_hz);
        u32::try_from(num / den).ok()
    }

    pub fn nominal_buffer_latency_us(&self, sample_rate_hz: u32) -> Option<u32> {
        if sample_rate_hz == 0 {
            return None;
        }
        let num = u64::from(self.buffer_size_frames).checked_mul(1_000_000)?;
        let den = u64::from(sample_rate_hz);
        u32::try_from(num / den).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaResampleSpec {
    pub client_rate_hz: u32,
    pub slave_rate_hz: u32,
    pub enable_rate_conversion: bool,
    pub converter_profile: AlsaResamplerProfile,
    pub max_ratio_permille: u32,
    pub allow_non_integer_ratio: bool,
}

impl AlsaResampleSpec {
    pub fn ratio_reduced(&self) -> Option<(u32, u32)> {
        if self.client_rate_hz == 0 || self.slave_rate_hz == 0 {
            return None;
        }
        let d = gcd_u32(self.client_rate_hz, self.slave_rate_hz);
        Some((self.client_rate_hz / d, self.slave_rate_hz / d))
    }

    pub fn is_integer_ratio(&self) -> bool {
        let Some((num, den)) = self.ratio_reduced() else {
            return false;
        };
        num == 1 || den == 1
    }

    pub fn ratio_factor_permille(&self) -> Option<u32> {
        let (hi, lo) = if self.client_rate_hz >= self.slave_rate_hz {
            (self.client_rate_hz, self.slave_rate_hz)
        } else {
            (self.slave_rate_hz, self.client_rate_hz)
        };
        if lo == 0 {
            return None;
        }
        let scaled = u64::from(hi).checked_mul(1_000)?;
        u32::try_from(scaled / u64::from(lo)).ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaDmixSharedConfig {
    pub profile_id: String,
    pub plugin_kind: AlsaSharedPluginKind,
    pub slave_pcm: String,
    pub ipc: AlsaIpcPermissionSpec,
    pub period: AlsaPeriodAlignmentSpec,
    pub resample: AlsaResampleSpec,
    pub bindings: BTreeMap<u16, u16>,
    pub enabled_flags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaDmixValidationReport {
    pub profile_id: String,
    pub plugin_kind: AlsaSharedPluginKind,
    pub effective_ipc_key: i32,
    pub period_count: u32,
    pub period_bytes: u64,
    pub buffer_bytes: u64,
    pub nominal_period_us: u32,
    pub nominal_buffer_latency_us: u32,
    pub ratio_reduced: (u32, u32),
    pub ratio_factor_permille: u32,
    pub requires_resampling: bool,
    pub non_integer_resampling: bool,
    pub binding_count: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaSharedIpcConflict {
    pub effective_ipc_key: i32,
    pub profiles: Vec<String>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsaSharedBatchAudit {
    pub valid_reports: BTreeMap<String, AlsaDmixValidationReport>,
    pub invalid_profiles: BTreeMap<String, String>,
    pub conflicts: Vec<AlsaSharedIpcConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaDmixSpecError {
    EmptyProfileId,
    EmptySlavePcm,
    InvalidIpcKey {
        key: i32,
    },
    IpcKeyUidOverflow {
        base_key: i32,
        uid: u32,
    },
    InvalidIpcPermission {
        perm_octal: u32,
    },
    WorldWritableIpcPermission {
        perm_octal: u32,
    },
    MissingOwnerReadWrite {
        perm_octal: u32,
    },
    MissingGroupIdForGroupPermission {
        perm_octal: u32,
    },
    InvalidChannelCount {
        channels: u16,
    },
    InvalidHwAlignment {
        alignment: u32,
    },
    InvalidPeriodSize {
        period_size_frames: u32,
    },
    PeriodNotAligned {
        period_size_frames: u32,
        hw_alignment_frames: u32,
    },
    InvalidBufferSize {
        buffer_size_frames: u32,
        period_size_frames: u32,
    },
    InvalidPeriodCount {
        period_count: u32,
    },
    PeriodTimeMismatch {
        configured_us: u32,
        nominal_us: u32,
        tolerance_us: u32,
    },
    ByteSizeOverflow,
    UnsupportedSampleRate {
        label: &'static str,
        rate_hz: u32,
    },
    RateConversionDisabled {
        client_rate_hz: u32,
        slave_rate_hz: u32,
    },
    MissingResamplerProfile {
        client_rate_hz: u32,
        slave_rate_hz: u32,
    },
    ResampleRatioExceeded {
        actual_permille: u32,
        max_permille: u32,
    },
    NonIntegerRatioDisallowed {
        num: u32,
        den: u32,
    },
    InvalidChannelBinding {
        client_ch: u16,
        slave_ch: u16,
        channels: u16,
    },
    DuplicateSlaveChannelBinding {
        slave_ch: u16,
    },
    UnsupportedFlag {
        flag: String,
    },
}

impl fmt::Display for AlsaDmixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProfileId => write!(f, "配置标识不能为空"),
            Self::EmptySlavePcm => write!(f, "从设备 PCM 名称不能为空"),
            Self::InvalidIpcKey { key } => {
                write!(f, "IPC 键必须为正整数，当前值: {key}")
            }
            Self::IpcKeyUidOverflow { base_key, uid } => {
                write!(f, "IPC 键叠加用户 ID 溢出，基础键: {base_key}，UID: {uid}")
            }
            Self::InvalidIpcPermission { perm_octal } => {
                write!(
                    f,
                    "IPC 权限位超出有效范围 0o000..=0o777，当前值: 0o{perm_octal:o}"
                )
            }
            Self::WorldWritableIpcPermission { perm_octal } => {
                write!(f, "禁止使用全局可写 IPC 权限，当前值: 0o{perm_octal:o}")
            }
            Self::MissingOwnerReadWrite { perm_octal } => {
                write!(
                    f,
                    "IPC 权限必须包含所有者读写位(0o600)，当前值: 0o{perm_octal:o}"
                )
            }
            Self::MissingGroupIdForGroupPermission { perm_octal } => {
                write!(f, "已开启组权限(0o{perm_octal:o})但未指定 ipc_gid")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "通道数必须在 1..=128 范围内，当前值: {channels}")
            }
            Self::InvalidHwAlignment { alignment } => {
                write!(
                    f,
                    "硬件周期对齐帧数必须为大于零的 2 的幂，当前值: {alignment}"
                )
            }
            Self::InvalidPeriodSize { period_size_frames } => {
                write!(
                    f,
                    "周期帧数必须在 16..=65536 范围内，当前值: {period_size_frames}"
                )
            }
            Self::PeriodNotAligned {
                period_size_frames,
                hw_alignment_frames,
            } => write!(
                f,
                "周期帧数 {period_size_frames} 未按硬件边界 {hw_alignment_frames} 对齐"
            ),
            Self::InvalidBufferSize {
                buffer_size_frames,
                period_size_frames,
            } => write!(
                f,
                "缓冲区帧数 {buffer_size_frames} 必须为周期帧数 {period_size_frames} 的整数倍"
            ),
            Self::InvalidPeriodCount { period_count } => {
                write!(f, "周期数量必须在 2..=64 范围内，当前值: {period_count}")
            }
            Self::PeriodTimeMismatch {
                configured_us,
                nominal_us,
                tolerance_us,
            } => write!(
                f,
                "周期时长 {configured_us}us 与标称值 {nominal_us}us 偏差超出容限 {tolerance_us}us"
            ),
            Self::ByteSizeOverflow => write!(f, "帧字节数计算发生整数溢出"),
            Self::UnsupportedSampleRate { label, rate_hz } => {
                write!(f, "{label}采样率 {rate_hz}Hz 超出支持范围 8000..=384000Hz")
            }
            Self::RateConversionDisabled {
                client_rate_hz,
                slave_rate_hz,
            } => write!(
                f,
                "客户端采样率 {client_rate_hz}Hz 与从设备 {slave_rate_hz}Hz 不一致且未启用重采样"
            ),
            Self::MissingResamplerProfile {
                client_rate_hz,
                slave_rate_hz,
            } => write!(
                f,
                "采样率 {client_rate_hz}Hz 与 {slave_rate_hz}Hz 不一致但未选择重采样器配置"
            ),
            Self::ResampleRatioExceeded {
                actual_permille,
                max_permille,
            } => write!(
                f,
                "重采样倍率千分比 {actual_permille} 超出允许上限 {max_permille}"
            ),
            Self::NonIntegerRatioDisallowed { num, den } => {
                write!(f, "当前策略禁止非整数重采样比 {num}:{den}")
            }
            Self::InvalidChannelBinding {
                client_ch,
                slave_ch,
                channels,
            } => write!(
                f,
                "通道映射 {client_ch}->{slave_ch} 超出通道范围 0..{channels}"
            ),
            Self::DuplicateSlaveChannelBinding { slave_ch } => {
                write!(f, "从设备通道 {slave_ch} 存在重复绑定")
            }
            Self::UnsupportedFlag { flag } => {
                write!(f, "存在不支持的配置标记: {flag}")
            }
        }
    }
}

impl std::error::Error for AlsaDmixSpecError {}

pub fn validate_alsa_dmix_shared_config(
    config: &AlsaDmixSharedConfig,
    uid: u32,
) -> Result<AlsaDmixValidationReport, AlsaDmixSpecError> {
    if config.profile_id.trim().is_empty() {
        return Err(AlsaDmixSpecError::EmptyProfileId);
    }
    if config.slave_pcm.trim().is_empty() {
        return Err(AlsaDmixSpecError::EmptySlavePcm);
    }

    let effective_ipc_key = config.ipc.effective_ipc_key(uid)?;
    if config.ipc.ipc_perm_octal > 0o777 {
        return Err(AlsaDmixSpecError::InvalidIpcPermission {
            perm_octal: config.ipc.ipc_perm_octal,
        });
    }
    if (config.ipc.other_bits() & 0o2) != 0 {
        return Err(AlsaDmixSpecError::WorldWritableIpcPermission {
            perm_octal: config.ipc.ipc_perm_octal,
        });
    }
    if (config.ipc.owner_bits() & 0o6) != 0o6 {
        return Err(AlsaDmixSpecError::MissingOwnerReadWrite {
            perm_octal: config.ipc.ipc_perm_octal,
        });
    }
    if config.ipc.require_gid_for_group_access
        && config.ipc.group_bits() != 0
        && config.ipc.ipc_gid.is_none()
    {
        return Err(AlsaDmixSpecError::MissingGroupIdForGroupPermission {
            perm_octal: config.ipc.ipc_perm_octal,
        });
    }

    if config.period.channels == 0 || config.period.channels > 128 {
        return Err(AlsaDmixSpecError::InvalidChannelCount {
            channels: config.period.channels,
        });
    }
    if config.period.hw_alignment_frames == 0
        || !config.period.hw_alignment_frames.is_power_of_two()
    {
        return Err(AlsaDmixSpecError::InvalidHwAlignment {
            alignment: config.period.hw_alignment_frames,
        });
    }
    if config.period.period_size_frames < 16 || config.period.period_size_frames > 65_536 {
        return Err(AlsaDmixSpecError::InvalidPeriodSize {
            period_size_frames: config.period.period_size_frames,
        });
    }
    if !config
        .period
        .period_size_frames
        .is_multiple_of(config.period.hw_alignment_frames)
    {
        return Err(AlsaDmixSpecError::PeriodNotAligned {
            period_size_frames: config.period.period_size_frames,
            hw_alignment_frames: config.period.hw_alignment_frames,
        });
    }
    let period_count =
        config
            .period
            .period_count()
            .ok_or(AlsaDmixSpecError::InvalidBufferSize {
                buffer_size_frames: config.period.buffer_size_frames,
                period_size_frames: config.period.period_size_frames,
            })?;
    if !(2..=64).contains(&period_count) {
        return Err(AlsaDmixSpecError::InvalidPeriodCount { period_count });
    }

    let period_bytes = config
        .period
        .period_bytes()
        .ok_or(AlsaDmixSpecError::ByteSizeOverflow)?;
    let buffer_bytes = config
        .period
        .buffer_bytes()
        .ok_or(AlsaDmixSpecError::ByteSizeOverflow)?;

    if !(8_000..=384_000).contains(&config.resample.client_rate_hz) {
        return Err(AlsaDmixSpecError::UnsupportedSampleRate {
            label: "客户端",
            rate_hz: config.resample.client_rate_hz,
        });
    }
    if !(8_000..=384_000).contains(&config.resample.slave_rate_hz) {
        return Err(AlsaDmixSpecError::UnsupportedSampleRate {
            label: "从设备",
            rate_hz: config.resample.slave_rate_hz,
        });
    }

    let nominal_period_us = config
        .period
        .nominal_period_us(config.resample.slave_rate_hz)
        .ok_or(AlsaDmixSpecError::ByteSizeOverflow)?;
    let nominal_buffer_latency_us = config
        .period
        .nominal_buffer_latency_us(config.resample.slave_rate_hz)
        .ok_or(AlsaDmixSpecError::ByteSizeOverflow)?;

    if let Some(configured_us) = config.period.period_time_us {
        let diff = configured_us.abs_diff(nominal_period_us);
        if diff > config.period.period_time_tolerance_us {
            return Err(AlsaDmixSpecError::PeriodTimeMismatch {
                configured_us,
                nominal_us: nominal_period_us,
                tolerance_us: config.period.period_time_tolerance_us,
            });
        }
    }

    let requires_resampling = config.resample.client_rate_hz != config.resample.slave_rate_hz;
    let ratio_reduced =
        config
            .resample
            .ratio_reduced()
            .ok_or(AlsaDmixSpecError::UnsupportedSampleRate {
                label: "客户端",
                rate_hz: config.resample.client_rate_hz,
            })?;
    let ratio_factor_permille = config.resample.ratio_factor_permille().ok_or(
        AlsaDmixSpecError::UnsupportedSampleRate {
            label: "从设备",
            rate_hz: config.resample.slave_rate_hz,
        },
    )?;
    let non_integer_resampling = requires_resampling && !config.resample.is_integer_ratio();

    if requires_resampling {
        if !config.resample.enable_rate_conversion {
            return Err(AlsaDmixSpecError::RateConversionDisabled {
                client_rate_hz: config.resample.client_rate_hz,
                slave_rate_hz: config.resample.slave_rate_hz,
            });
        }
        if !config.resample.converter_profile.supports_conversion() {
            return Err(AlsaDmixSpecError::MissingResamplerProfile {
                client_rate_hz: config.resample.client_rate_hz,
                slave_rate_hz: config.resample.slave_rate_hz,
            });
        }
        if ratio_factor_permille > config.resample.max_ratio_permille {
            return Err(AlsaDmixSpecError::ResampleRatioExceeded {
                actual_permille: ratio_factor_permille,
                max_permille: config.resample.max_ratio_permille,
            });
        }
        if non_integer_resampling && !config.resample.allow_non_integer_ratio {
            return Err(AlsaDmixSpecError::NonIntegerRatioDisallowed {
                num: ratio_reduced.0,
                den: ratio_reduced.1,
            });
        }
    }

    let mut seen_slave_channels = BTreeSet::new();
    for (&client_ch, &slave_ch) in &config.bindings {
        if client_ch >= config.period.channels || slave_ch >= config.period.channels {
            return Err(AlsaDmixSpecError::InvalidChannelBinding {
                client_ch,
                slave_ch,
                channels: config.period.channels,
            });
        }
        if !seen_slave_channels.insert(slave_ch) {
            return Err(AlsaDmixSpecError::DuplicateSlaveChannelBinding { slave_ch });
        }
    }

    let allowed_flags = allowed_config_flags();
    for flag in &config.enabled_flags {
        if !allowed_flags.contains(flag.as_str()) {
            return Err(AlsaDmixSpecError::UnsupportedFlag { flag: flag.clone() });
        }
    }

    let mut warnings = Vec::new();
    if non_integer_resampling {
        warnings.push(format!(
            "非整数重采样比 {}:{} 可能引入额外相位抖动与缓冲延迟",
            ratio_reduced.0, ratio_reduced.1
        ));
    }
    if config.ipc.other_bits() != 0 {
        warnings.push(format!(
            "IPC 权限包含其他用户访问位 0o{:o}，建议收紧为 0o660 或 0o600",
            config.ipc.ipc_perm_octal
        ));
    }
    if period_count == 2 {
        warnings.push("双周期缓冲延迟较低，但高负载下欠载或溢出风险较高".to_string());
    }

    Ok(AlsaDmixValidationReport {
        profile_id: config.profile_id.clone(),
        plugin_kind: config.plugin_kind,
        effective_ipc_key,
        period_count,
        period_bytes,
        buffer_bytes,
        nominal_period_us,
        nominal_buffer_latency_us,
        ratio_reduced,
        ratio_factor_permille,
        requires_resampling,
        non_integer_resampling,
        binding_count: config.bindings.len(),
        warnings,
    })
}

pub fn audit_shared_ipc_configs(
    configs: &[AlsaDmixSharedConfig],
    uid: u32,
) -> AlsaSharedBatchAudit {
    let mut valid_reports = BTreeMap::new();
    let mut invalid_profiles = BTreeMap::new();
    let mut key_groups: BTreeMap<i32, Vec<&AlsaDmixSharedConfig>> = BTreeMap::new();

    for cfg in configs {
        match validate_alsa_dmix_shared_config(cfg, uid) {
            Ok(report) => {
                key_groups
                    .entry(report.effective_ipc_key)
                    .or_default()
                    .push(cfg);
                valid_reports.insert(cfg.profile_id.clone(), report);
            }
            Err(err) => {
                invalid_profiles.insert(cfg.profile_id.clone(), err.to_string());
            }
        }
    }

    let mut conflicts = Vec::new();
    for (key, group) in key_groups {
        if group.len() < 2 {
            continue;
        }
        let first = group[0];
        let mut reasons = BTreeSet::new();
        let mut profiles = Vec::with_capacity(group.len());
        for item in &group {
            profiles.push(item.profile_id.clone());
            if item.plugin_kind != first.plugin_kind {
                reasons.insert("混音插件类型不一致(dmix 与 dsnoop 共用 IPC 键)");
            }
            if item.slave_pcm != first.slave_pcm {
                reasons.insert("从设备 PCM 名称不一致");
            }
            if item.resample.slave_rate_hz != first.resample.slave_rate_hz {
                reasons.insert("从设备采样率不一致");
            }
            if item.period.period_size_frames != first.period.period_size_frames {
                reasons.insert("周期帧数不一致");
            }
            if item.period.buffer_size_frames != first.period.buffer_size_frames {
                reasons.insert("缓冲区帧数不一致");
            }
            if item.period.sample_format != first.period.sample_format {
                reasons.insert("采样格式不一致");
            }
        }
        if !reasons.is_empty() {
            let reason_list: Vec<&str> = reasons.into_iter().collect();
            conflicts.push(AlsaSharedIpcConflict {
                effective_ipc_key: key,
                profiles,
                reason: reason_list.join("；"),
            });
        }
    }

    AlsaSharedBatchAudit {
        valid_reports,
        invalid_profiles,
        conflicts,
    }
}

fn allowed_config_flags() -> BTreeSet<&'static str> {
    let mut set = BTreeSet::new();
    set.insert("slowptr");
    set.insert("ipc_key_add_uid");
    set.insert("nonblock");
    set.insert("rate_converter");
    set.insert("hw_ptr_alignment");
    set.insert("strict_period_time");
    set
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

#[cfg(test)]
mod tests;
