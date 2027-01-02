use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_RAW_MODE_OS_BUILD: u32 = 10_240;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioStreamCategory {
    Other,
    Communications,
    Media,
    GameEffects,
    GameMedia,
    Alerts,
    SoundEffects,
}

impl AudioStreamCategory {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Other => "其他",
            Self::Communications => "通信",
            Self::Media => "媒体",
            Self::GameEffects => "游戏音效",
            Self::GameMedia => "游戏媒体",
            Self::Alerts => "告警",
            Self::SoundEffects => "系统音效",
        }
    }

    pub fn supports_raw_mode(self) -> bool {
        matches!(
            self,
            Self::Other | Self::Media | Self::GameEffects | Self::GameMedia
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioSignalProcessingMode {
    Default,
    Raw,
    Communications,
    Speech,
    Movie,
    Media,
    Notification,
}

impl AudioSignalProcessingMode {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Default => "默认模式",
            Self::Raw => "Raw 原始模式",
            Self::Communications => "通信模式",
            Self::Speech => "语音模式",
            Self::Movie => "电影模式",
            Self::Media => "媒体模式",
            Self::Notification => "通知模式",
        }
    }

    pub fn is_raw(self) -> bool {
        matches!(self, Self::Raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ApoEffectKind {
    StreamEffectSfx,
    ModeEffectMfx,
    EndpointEffectEfx,
    SpatialAudio,
    VendorEnhancement,
    AcousticEchoCancellation,
    NoiseSuppression,
    AutomaticGainControl,
    LimiterProtection,
}

impl ApoEffectKind {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::StreamEffectSfx => "流音效处理 (SFX)",
            Self::ModeEffectMfx => "模式音效处理 (MFX)",
            Self::EndpointEffectEfx => "端点音效处理 (EFX)",
            Self::SpatialAudio => "空间音频处理",
            Self::VendorEnhancement => "厂商增强音效",
            Self::AcousticEchoCancellation => "声学回声消除",
            Self::NoiseSuppression => "噪声抑制",
            Self::AutomaticGainControl => "自动增益控制",
            Self::LimiterProtection => "硬件保护限幅",
        }
    }

    pub fn is_bypassable_in_raw(self) -> bool {
        !matches!(self, Self::LimiterProtection)
    }

    pub fn typical_latency_us(self) -> u32 {
        match self {
            Self::StreamEffectSfx => 1_200,
            Self::ModeEffectMfx => 1_800,
            Self::EndpointEffectEfx => 2_500,
            Self::SpatialAudio => 6_000,
            Self::VendorEnhancement => 3_500,
            Self::AcousticEchoCancellation => 8_000,
            Self::NoiseSuppression => 5_000,
            Self::AutomaticGainControl => 2_200,
            Self::LimiterProtection => 400,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WasapiShareMode {
    Shared,
    Exclusive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RawModeRequestPolicy {
    RequireRaw,
    PreferRawFallbackDefault,
    PreferRawFallbackExclusive,
    AllowProtectedEfxOnly,
    AlwaysDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnsupportedRawReason {
    DeviceDoesNotAdvertiseRaw,
    OsVersionBelowThreshold,
    DriverBlacklistMatched,
    EndpointCategoryDisallowed,
    SystemPolicyDisabled,
    MandatoryEfxProtectionRequired,
    FormatIncompatibleInRawMode,
    InitializePropertyStoreRejected,
    HresultRejected(i32),
    PolicyRequestedDefault,
}

impl UnsupportedRawReason {
    pub fn description_zh(self) -> String {
        match self {
            Self::DeviceDoesNotAdvertiseRaw => "设备端点未声明支持 WASAPI Raw 模式".to_string(),
            Self::OsVersionBelowThreshold => "当前操作系统构建号低于 Raw 模式最低要求".to_string(),
            Self::DriverBlacklistMatched => "当前驱动版本命中异常 Raw 模式黑名单".to_string(),
            Self::EndpointCategoryDisallowed => "所选音频流类别不支持 Raw 模式协商".to_string(),
            Self::SystemPolicyDisabled => "系统音频策略禁用了 Raw 模式旁通".to_string(),
            Self::MandatoryEfxProtectionRequired => {
                "端点强制保留硬件保护限幅 EFX，无法完全旁通".to_string()
            }
            Self::FormatIncompatibleInRawMode => "当前音频格式在 Raw 模式下不受支持".to_string(),
            Self::InitializePropertyStoreRejected => {
                "音频客户端属性存储拒绝写入 Raw 模式标记".to_string()
            }
            Self::HresultRejected(code) => {
                format!("底层 WASAPI 接口拒绝 Raw 模式协商，错误码：0x{code:08X}")
            }
            Self::PolicyRequestedDefault => "调用策略指定直接使用默认处理模式".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackAction {
    NoneUsedRaw,
    NoneUsedExclusive,
    UsedRawWithProtectedEfx,
    FallbackToSharedDefault,
    FallbackToSharedDefaultWarnEnhancements,
    FallbackToExclusive,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WasapiRawNegotiationError {
    EmptyEndpointId,
    EmptyDriverKey,
    InvalidSampleRate(u32),
    InvalidChannels(u16),
    UnsupportedBitDepth(u16),
    InvalidOsBuild(u32),
    MandatoryRawRejected {
        endpoint_id: String,
        reason: UnsupportedRawReason,
    },
    ExclusiveFallbackUnavailable {
        endpoint_id: String,
    },
}

impl fmt::Display for WasapiRawNegotiationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEndpointId => write!(f, "音频端点标识不能为空"),
            Self::EmptyDriverKey => write!(f, "驱动标识不能为空"),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出有效范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::InvalidChannels(channels) => {
                write!(
                    f,
                    "声道数 {channels} 超出有效范围 {MIN_CHANNELS}..={MAX_CHANNELS}"
                )
            }
            Self::UnsupportedBitDepth(bits) => {
                write!(f, "位深 {bits} 不受支持，仅允许 16、24 或 32 位")
            }
            Self::InvalidOsBuild(build) => write!(f, "无效的操作系统构建号：{build}"),
            Self::MandatoryRawRejected {
                endpoint_id,
                reason,
            } => write!(
                f,
                "端点 {endpoint_id} 强制要求 Raw 模式但协商失败：{}",
                reason.description_zh()
            ),
            Self::ExclusiveFallbackUnavailable { endpoint_id } => {
                write!(f, "端点 {endpoint_id} 不支持独占模式回退")
            }
        }
    }
}

impl std::error::Error for WasapiRawNegotiationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormatSpec {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bit_depth: u16,
}

impl AudioFormatSpec {
    pub fn validate(&self) -> Result<(), WasapiRawNegotiationError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(WasapiRawNegotiationError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(WasapiRawNegotiationError::InvalidChannels(self.channels));
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(WasapiRawNegotiationError::UnsupportedBitDepth(
                self.bit_depth,
            ));
        }
        Ok(())
    }

    pub fn estimated_frames_for_us(&self, latency_us: u32) -> u32 {
        let frames = u64::from(self.sample_rate_hz) * u64::from(latency_us) / 1_000_000;
        u32::try_from(frames).unwrap_or(u32::MAX)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApoChainDescriptor {
    pub active_effects: BTreeSet<ApoEffectKind>,
    pub mandatory_protection_efx: bool,
    pub system_policy_forces_enhancements: bool,
}

impl ApoChainDescriptor {
    pub fn new(active_effects: BTreeSet<ApoEffectKind>) -> Self {
        let mandatory_protection_efx = active_effects.contains(&ApoEffectKind::LimiterProtection);
        Self {
            active_effects,
            mandatory_protection_efx,
            system_policy_forces_enhancements: false,
        }
    }

    pub fn total_estimated_latency_us(&self) -> u32 {
        self.active_effects.iter().fold(0u32, |acc, effect| {
            acc.saturating_add(effect.typical_latency_us())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiDeviceProfile {
    pub endpoint_id: String,
    pub driver_key: String,
    pub advertises_raw_mode: bool,
    pub supports_exclusive_mode: bool,
    pub supported_raw_sample_rates_hz: BTreeSet<u32>,
    pub supported_raw_bit_depths: BTreeSet<u16>,
    pub max_raw_channels: u16,
    pub apo_chain: ApoChainDescriptor,
}

impl WasapiDeviceProfile {
    pub fn supports_format_in_raw(&self, format: &AudioFormatSpec) -> bool {
        self.supported_raw_sample_rates_hz
            .contains(&format.sample_rate_hz)
            && self.supported_raw_bit_depths.contains(&format.bit_depth)
            && format.channels <= self.max_raw_channels
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationInput {
    pub device: WasapiDeviceProfile,
    pub requested_share_mode: WasapiShareMode,
    pub requested_category: AudioStreamCategory,
    pub policy: RawModeRequestPolicy,
    pub os_build: u32,
    pub format: AudioFormatSpec,
    pub property_store_rejected: bool,
    pub simulated_hresult: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApoBypassAuditEntry {
    pub stage_order: u16,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasapiRawNegotiationReport {
    pub endpoint_id: String,
    pub effective_share_mode: WasapiShareMode,
    pub effective_processing_mode: AudioSignalProcessingMode,
    pub fallback_action: FallbackAction,
    pub rejection_reason: Option<UnsupportedRawReason>,
    pub bypassed_effects: BTreeSet<ApoEffectKind>,
    pub retained_effects: BTreeSet<ApoEffectKind>,
    pub estimated_apo_latency_us: u32,
    pub estimated_apo_latency_frames: u32,
    pub enhancements_warning_required: bool,
    pub audit_trail: Vec<ApoBypassAuditEntry>,
}

impl WasapiRawNegotiationReport {
    pub fn is_raw_active(&self) -> bool {
        self.effective_processing_mode.is_raw()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeApoDriftAlert {
    pub endpoint_id: String,
    pub unexpected_active_effects: BTreeSet<ApoEffectKind>,
    pub recommended_action_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NegotiationBatchSummary {
    pub total_endpoints: usize,
    pub raw_granted: usize,
    pub raw_with_protected_efx: usize,
    pub exclusive_direct: usize,
    pub fallback_default: usize,
    pub fallback_exclusive: usize,
    pub enhancements_warned: usize,
    pub max_estimated_latency_us: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApoBypassNegotiator {
    driver_blacklist: BTreeSet<String>,
    cached_reports: BTreeMap<String, WasapiRawNegotiationReport>,
}

impl ApoBypassNegotiator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_blacklisted_driver(
        &mut self,
        driver_key: &str,
    ) -> Result<(), WasapiRawNegotiationError> {
        let normalized = driver_key.trim().to_ascii_lowercase();
        if normalized.is_empty() {
            return Err(WasapiRawNegotiationError::EmptyDriverKey);
        }
        self.driver_blacklist.insert(normalized);
        Ok(())
    }

    pub fn is_driver_blacklisted(&self, driver_key: &str) -> bool {
        let normalized = driver_key.trim().to_ascii_lowercase();
        self.driver_blacklist.contains(&normalized)
    }

    pub fn cached_report(&self, endpoint_id: &str) -> Option<&WasapiRawNegotiationReport> {
        self.cached_reports.get(endpoint_id.trim())
    }

    pub fn cached_reports(&self) -> &BTreeMap<String, WasapiRawNegotiationReport> {
        &self.cached_reports
    }

    pub fn clear_cache(&mut self) {
        self.cached_reports.clear();
    }

    pub fn negotiate(
        &mut self,
        input: &NegotiationInput,
    ) -> Result<WasapiRawNegotiationReport, WasapiRawNegotiationError> {
        let endpoint_id = input.device.endpoint_id.trim();
        if endpoint_id.is_empty() {
            return Err(WasapiRawNegotiationError::EmptyEndpointId);
        }
        if input.device.driver_key.trim().is_empty() {
            return Err(WasapiRawNegotiationError::EmptyDriverKey);
        }
        if input.os_build == 0 {
            return Err(WasapiRawNegotiationError::InvalidOsBuild(input.os_build));
        }
        input.format.validate()?;

        let mut audit = Vec::new();
        audit.push(ApoBypassAuditEntry {
            stage_order: 1,
            detail_zh: format!(
                "开始协商端点 {endpoint_id}，类别：{}，策略：{:?}",
                input.requested_category.as_label(),
                input.policy
            ),
        });

        if input.requested_share_mode == WasapiShareMode::Exclusive {
            let bypassed = input.device.apo_chain.active_effects.clone();
            audit.push(ApoBypassAuditEntry {
                stage_order: 2,
                detail_zh: "已选择独占模式，绕过系统混音器与软件 APO 链路".to_string(),
            });
            let report = WasapiRawNegotiationReport {
                endpoint_id: endpoint_id.to_string(),
                effective_share_mode: WasapiShareMode::Exclusive,
                effective_processing_mode: AudioSignalProcessingMode::Default,
                fallback_action: FallbackAction::NoneUsedExclusive,
                rejection_reason: None,
                bypassed_effects: bypassed,
                retained_effects: BTreeSet::new(),
                estimated_apo_latency_us: 0,
                estimated_apo_latency_frames: 0,
                enhancements_warning_required: false,
                audit_trail: audit,
            };
            self.cached_reports
                .insert(endpoint_id.to_string(), report.clone());
            return Ok(report);
        }

        if input.policy == RawModeRequestPolicy::AlwaysDefault {
            let retained = input.device.apo_chain.active_effects.clone();
            let latency_us = input.device.apo_chain.total_estimated_latency_us();
            let warn = !retained.is_empty();
            audit.push(ApoBypassAuditEntry {
                stage_order: 2,
                detail_zh: UnsupportedRawReason::PolicyRequestedDefault.description_zh(),
            });
            let report = WasapiRawNegotiationReport {
                endpoint_id: endpoint_id.to_string(),
                effective_share_mode: WasapiShareMode::Shared,
                effective_processing_mode: AudioSignalProcessingMode::Default,
                fallback_action: if warn {
                    FallbackAction::FallbackToSharedDefaultWarnEnhancements
                } else {
                    FallbackAction::FallbackToSharedDefault
                },
                rejection_reason: Some(UnsupportedRawReason::PolicyRequestedDefault),
                bypassed_effects: BTreeSet::new(),
                retained_effects: retained,
                estimated_apo_latency_us: latency_us,
                estimated_apo_latency_frames: input.format.estimated_frames_for_us(latency_us),
                enhancements_warning_required: warn,
                audit_trail: audit,
            };
            self.cached_reports
                .insert(endpoint_id.to_string(), report.clone());
            return Ok(report);
        }

        let failure_reason = self.evaluate_raw_blocker(input);

        if let Some(reason) = failure_reason {
            audit.push(ApoBypassAuditEntry {
                stage_order: 2,
                detail_zh: format!("Raw 模式受阻：{}", reason.description_zh()),
            });
            let report = self.apply_fallback(endpoint_id, input, reason, audit)?;
            self.cached_reports
                .insert(endpoint_id.to_string(), report.clone());
            return Ok(report);
        }

        let mut bypassed = BTreeSet::new();
        let mut retained = BTreeSet::new();
        for effect in &input.device.apo_chain.active_effects {
            if effect.is_bypassable_in_raw() {
                bypassed.insert(*effect);
            } else {
                retained.insert(*effect);
            }
        }
        let latency_us = retained.iter().fold(0u32, |acc, effect| {
            acc.saturating_add(effect.typical_latency_us())
        });
        let has_protected = !retained.is_empty();
        audit.push(ApoBypassAuditEntry {
            stage_order: 2,
            detail_zh: if has_protected {
                "已启用 Raw 模式并保留硬件保护限幅 EFX".to_string()
            } else {
                "已启用 Raw 模式并完全旁通所有软件 APO 效果".to_string()
            },
        });

        let report = WasapiRawNegotiationReport {
            endpoint_id: endpoint_id.to_string(),
            effective_share_mode: WasapiShareMode::Shared,
            effective_processing_mode: AudioSignalProcessingMode::Raw,
            fallback_action: if has_protected {
                FallbackAction::UsedRawWithProtectedEfx
            } else {
                FallbackAction::NoneUsedRaw
            },
            rejection_reason: None,
            bypassed_effects: bypassed,
            retained_effects: retained,
            estimated_apo_latency_us: latency_us,
            estimated_apo_latency_frames: input.format.estimated_frames_for_us(latency_us),
            enhancements_warning_required: false,
            audit_trail: audit,
        };
        self.cached_reports
            .insert(endpoint_id.to_string(), report.clone());
        Ok(report)
    }

    fn evaluate_raw_blocker(&self, input: &NegotiationInput) -> Option<UnsupportedRawReason> {
        if input.os_build < MIN_RAW_MODE_OS_BUILD {
            return Some(UnsupportedRawReason::OsVersionBelowThreshold);
        }
        if self.is_driver_blacklisted(&input.device.driver_key) {
            return Some(UnsupportedRawReason::DriverBlacklistMatched);
        }
        if input.device.apo_chain.system_policy_forces_enhancements {
            return Some(UnsupportedRawReason::SystemPolicyDisabled);
        }
        if !input.device.advertises_raw_mode {
            return Some(UnsupportedRawReason::DeviceDoesNotAdvertiseRaw);
        }
        if !input.requested_category.supports_raw_mode() {
            return Some(UnsupportedRawReason::EndpointCategoryDisallowed);
        }
        if !input.device.supports_format_in_raw(&input.format) {
            return Some(UnsupportedRawReason::FormatIncompatibleInRawMode);
        }
        if input.device.apo_chain.mandatory_protection_efx
            && input.policy != RawModeRequestPolicy::AllowProtectedEfxOnly
        {
            return Some(UnsupportedRawReason::MandatoryEfxProtectionRequired);
        }
        if input.property_store_rejected {
            return Some(UnsupportedRawReason::InitializePropertyStoreRejected);
        }
        if let Some(code) = input.simulated_hresult {
            return Some(UnsupportedRawReason::HresultRejected(code));
        }
        None
    }

    fn apply_fallback(
        &self,
        endpoint_id: &str,
        input: &NegotiationInput,
        reason: UnsupportedRawReason,
        mut audit: Vec<ApoBypassAuditEntry>,
    ) -> Result<WasapiRawNegotiationReport, WasapiRawNegotiationError> {
        match input.policy {
            RawModeRequestPolicy::RequireRaw => {
                Err(WasapiRawNegotiationError::MandatoryRawRejected {
                    endpoint_id: endpoint_id.to_string(),
                    reason,
                })
            }
            RawModeRequestPolicy::PreferRawFallbackExclusive => {
                if input.device.supports_exclusive_mode {
                    audit.push(ApoBypassAuditEntry {
                        stage_order: 3,
                        detail_zh: "已回退至独占模式以规避系统 APO 处理".to_string(),
                    });
                    Ok(WasapiRawNegotiationReport {
                        endpoint_id: endpoint_id.to_string(),
                        effective_share_mode: WasapiShareMode::Exclusive,
                        effective_processing_mode: AudioSignalProcessingMode::Default,
                        fallback_action: FallbackAction::FallbackToExclusive,
                        rejection_reason: Some(reason),
                        bypassed_effects: input.device.apo_chain.active_effects.clone(),
                        retained_effects: BTreeSet::new(),
                        estimated_apo_latency_us: 0,
                        estimated_apo_latency_frames: 0,
                        enhancements_warning_required: false,
                        audit_trail: audit,
                    })
                } else {
                    audit.push(ApoBypassAuditEntry {
                        stage_order: 3,
                        detail_zh: "设备不支持独占模式，继续回退至共享默认模式".to_string(),
                    });
                    Ok(build_default_fallback_report(
                        endpoint_id,
                        input,
                        reason,
                        audit,
                    ))
                }
            }
            RawModeRequestPolicy::PreferRawFallbackDefault
            | RawModeRequestPolicy::AllowProtectedEfxOnly => {
                audit.push(ApoBypassAuditEntry {
                    stage_order: 3,
                    detail_zh: "已安全回退至共享默认处理模式".to_string(),
                });
                Ok(build_default_fallback_report(
                    endpoint_id,
                    input,
                    reason,
                    audit,
                ))
            }
            RawModeRequestPolicy::AlwaysDefault => Ok(build_default_fallback_report(
                endpoint_id,
                input,
                reason,
                audit,
            )),
        }
    }

    pub fn summarize_cached(&self) -> NegotiationBatchSummary {
        let mut summary = NegotiationBatchSummary {
            total_endpoints: self.cached_reports.len(),
            ..NegotiationBatchSummary::default()
        };
        for report in self.cached_reports.values() {
            match report.fallback_action {
                FallbackAction::NoneUsedRaw => summary.raw_granted += 1,
                FallbackAction::UsedRawWithProtectedEfx => summary.raw_with_protected_efx += 1,
                FallbackAction::NoneUsedExclusive => summary.exclusive_direct += 1,
                FallbackAction::FallbackToExclusive => summary.fallback_exclusive += 1,
                FallbackAction::FallbackToSharedDefault
                | FallbackAction::FallbackToSharedDefaultWarnEnhancements => {
                    summary.fallback_default += 1;
                }
            }
            if report.enhancements_warning_required {
                summary.enhancements_warned += 1;
            }
            if report.estimated_apo_latency_us > summary.max_estimated_latency_us {
                summary.max_estimated_latency_us = report.estimated_apo_latency_us;
            }
        }
        summary
    }
}

fn build_default_fallback_report(
    endpoint_id: &str,
    input: &NegotiationInput,
    reason: UnsupportedRawReason,
    audit: Vec<ApoBypassAuditEntry>,
) -> WasapiRawNegotiationReport {
    let retained = input.device.apo_chain.active_effects.clone();
    let latency_us = input.device.apo_chain.total_estimated_latency_us();
    let warn = !retained.is_empty();
    WasapiRawNegotiationReport {
        endpoint_id: endpoint_id.to_string(),
        effective_share_mode: WasapiShareMode::Shared,
        effective_processing_mode: AudioSignalProcessingMode::Default,
        fallback_action: if warn {
            FallbackAction::FallbackToSharedDefaultWarnEnhancements
        } else {
            FallbackAction::FallbackToSharedDefault
        },
        rejection_reason: Some(reason),
        bypassed_effects: BTreeSet::new(),
        retained_effects: retained,
        estimated_apo_latency_us: latency_us,
        estimated_apo_latency_frames: input.format.estimated_frames_for_us(latency_us),
        enhancements_warning_required: warn,
        audit_trail: audit,
    }
}

pub fn detect_runtime_apo_drift(
    expected_report: &WasapiRawNegotiationReport,
    observed_active_effects: &BTreeSet<ApoEffectKind>,
) -> Option<RuntimeApoDriftAlert> {
    let unexpected: BTreeSet<ApoEffectKind> = observed_active_effects
        .difference(&expected_report.retained_effects)
        .copied()
        .collect();
    if unexpected.is_empty() {
        return None;
    }
    Some(RuntimeApoDriftAlert {
        endpoint_id: expected_report.endpoint_id.clone(),
        unexpected_active_effects: unexpected,
        recommended_action_zh:
            "检测到运行时系统音效被重新启用，建议重新执行 Raw 模式协商或提示用户关闭增强音效"
                .to_string(),
    })
}

#[cfg(test)]
mod tests;
