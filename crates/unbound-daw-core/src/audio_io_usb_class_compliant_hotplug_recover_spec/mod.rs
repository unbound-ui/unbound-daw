use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub type RecoverResult<T> = Result<T, HotplugRecoverError>;

const MAX_SUPPORTED_SAMPLE_RATE: u32 = 384_000;
const MIN_SUPPORTED_SAMPLE_RATE: u32 = 8_000;
const MAX_SUPPORTED_CHANNELS: usize = 256;
const MAX_BUFFER_FRAMES: usize = 65_536;
const MAX_AUDIT_RECORDS: usize = 512;
const DEFAULT_NON_FINITE_GUARD: f32 = 0.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugRecoverError {
    InvalidParameter {
        field: &'static str,
        reason: String,
    },
    EmptyDeviceIdentifier,
    InvalidSampleRate(u32),
    InvalidBufferFrames(usize),
    InvalidChannelCount(usize),
    DescriptorMismatch {
        expected: String,
        actual: String,
    },
    DeviceRegistryDuplicate {
        device_id: String,
    },
    DeviceNotFound {
        device_id: String,
    },
    AmbiguousDeviceMatch {
        candidate_count: usize,
    },
    NoCompatibleDeviceMatch,
    MuteGuardConfigInvalid(String),
    ChannelBufferLengthMismatch {
        expected_channels: usize,
        actual_channels: usize,
    },
    FrameCountMismatch {
        expected_frames: usize,
        actual_frames: usize,
    },
    DummyDriverNotActive,
    DummyDriverAlreadyActive,
    DummyFallbackBudgetExceeded {
        elapsed_us: u64,
        limit_us: u64,
    },
    ProfileNotCaptured,
    SampleRateNegotiationFailed {
        requested: u32,
        candidates: Vec<u32>,
    },
    ChannelMappingConflict {
        channel_index: usize,
        label: String,
    },
    IllegalStateTransition {
        from: String,
        event: String,
    },
    RetryBudgetExhausted {
        attempts: u32,
        max_attempts: u32,
    },
    ProbeTimedOut {
        elapsed_us: u64,
        timeout_us: u64,
    },
    ClockDomainMismatch {
        expected_domain: u8,
        actual_domain: u8,
    },
}

impl fmt::Display for HotplugRecoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter { field, reason } => {
                write!(f, "参数 {} 无效：{}", field, reason)
            }
            Self::EmptyDeviceIdentifier => write!(f, "设备标识不能为空"),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围（{}-{} Hz）",
                    rate, MIN_SUPPORTED_SAMPLE_RATE, MAX_SUPPORTED_SAMPLE_RATE
                )
            }
            Self::InvalidBufferFrames(frames) => {
                write!(
                    f,
                    "缓冲帧数 {} 超出允许范围（1-{}）",
                    frames, MAX_BUFFER_FRAMES
                )
            }
            Self::InvalidChannelCount(count) => {
                write!(
                    f,
                    "通道数 {} 超出允许范围（1-{}）",
                    count, MAX_SUPPORTED_CHANNELS
                )
            }
            Self::DescriptorMismatch { expected, actual } => {
                write!(f, "设备描述符不匹配，期望 {}，实际 {}", expected, actual)
            }
            Self::DeviceRegistryDuplicate { device_id } => {
                write!(f, "设备注册表已存在重复标识：{}", device_id)
            }
            Self::DeviceNotFound { device_id } => {
                write!(f, "未找到目标设备：{}", device_id)
            }
            Self::AmbiguousDeviceMatch { candidate_count } => {
                write!(f, "匹配到 {} 个并列候选设备，无法唯一确认", candidate_count)
            }
            Self::NoCompatibleDeviceMatch => {
                write!(f, "未找到满足指纹阈值的兼容 USB 音频设备")
            }
            Self::MuteGuardConfigInvalid(reason) => {
                write!(f, "瞬态静音保护配置无效：{}", reason)
            }
            Self::ChannelBufferLengthMismatch {
                expected_channels,
                actual_channels,
            } => {
                write!(
                    f,
                    "音频通道数量不匹配，期望 {}，实际 {}",
                    expected_channels, actual_channels
                )
            }
            Self::FrameCountMismatch {
                expected_frames,
                actual_frames,
            } => {
                write!(
                    f,
                    "音频帧数量不匹配，期望 {}，实际 {}",
                    expected_frames, actual_frames
                )
            }
            Self::DummyDriverNotActive => write!(f, "哑驱动当前未处于激活状态"),
            Self::DummyDriverAlreadyActive => write!(f, "哑驱动已处于激活状态"),
            Self::DummyFallbackBudgetExceeded {
                elapsed_us,
                limit_us,
            } => {
                write!(
                    f,
                    "哑驱动兜底持续 {} 微秒，已超过上限 {} 微秒",
                    elapsed_us, limit_us
                )
            }
            Self::ProfileNotCaptured => write!(f, "尚未捕获断连前的设备音频配置快照"),
            Self::SampleRateNegotiationFailed {
                requested,
                candidates,
            } => {
                write!(
                    f,
                    "采样率 {} Hz 协商失败，候选集合：{:?}",
                    requested, candidates
                )
            }
            Self::ChannelMappingConflict {
                channel_index,
                label,
            } => {
                write!(f, "通道映射发生冲突，索引 {} 标签 {}", channel_index, label)
            }
            Self::IllegalStateTransition { from, event } => {
                write!(f, "非法状态迁移：当前状态 {} 无法处理事件 {}", from, event)
            }
            Self::RetryBudgetExhausted {
                attempts,
                max_attempts,
            } => {
                write!(
                    f,
                    "重连重试次数已耗尽：已尝试 {} 次，上限 {} 次",
                    attempts, max_attempts
                )
            }
            Self::ProbeTimedOut {
                elapsed_us,
                timeout_us,
            } => {
                write!(
                    f,
                    "设备探测超时：已耗时 {} 微秒，超时阈值 {} 微秒",
                    elapsed_us, timeout_us
                )
            }
            Self::ClockDomainMismatch {
                expected_domain,
                actual_domain,
            } => {
                write!(
                    f,
                    "时钟域不匹配，期望域 {}，实际域 {}",
                    expected_domain, actual_domain
                )
            }
        }
    }
}

impl std::error::Error for HotplugRecoverError {}

fn validate_sample_rate(rate: u32) -> RecoverResult<()> {
    if !(MIN_SUPPORTED_SAMPLE_RATE..=MAX_SUPPORTED_SAMPLE_RATE).contains(&rate) {
        return Err(HotplugRecoverError::InvalidSampleRate(rate));
    }
    Ok(())
}

fn validate_buffer_frames(frames: usize) -> RecoverResult<()> {
    if frames == 0 || frames > MAX_BUFFER_FRAMES {
        return Err(HotplugRecoverError::InvalidBufferFrames(frames));
    }
    Ok(())
}

fn validate_channel_count(count: usize) -> RecoverResult<()> {
    if count == 0 || count > MAX_SUPPORTED_CHANNELS {
        return Err(HotplugRecoverError::InvalidChannelCount(count));
    }
    Ok(())
}

fn normalize_token(raw: &str) -> String {
    raw.trim().to_ascii_lowercase()
}

fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UsbAudioClassVersion {
    Uac1,
    Uac2,
    Uac3,
}

impl UsbAudioClassVersion {
    pub fn protocol_code(self) -> u8 {
        match self {
            Self::Uac1 => 0x00,
            Self::Uac2 => 0x20,
            Self::Uac3 => 0x30,
        }
    }

    pub fn from_protocol_code(code: u8) -> Option<Self> {
        match code {
            0x00 => Some(Self::Uac1),
            0x20 => Some(Self::Uac2),
            0x30 => Some(Self::Uac3),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Uac1 => "UAC1.0",
            Self::Uac2 => "UAC2.0",
            Self::Uac3 => "UAC3.0",
        }
    }

    pub fn supports_high_sample_rates(self) -> bool {
        matches!(self, Self::Uac2 | Self::Uac3)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UsbEndpointDirection {
    HostToDevice,
    DeviceToHost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UsbSyncType {
    None,
    Asynchronous,
    Adaptive,
    Synchronous,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct UsbEndpointSpec {
    pub address: u8,
    pub direction: UsbEndpointDirection,
    pub sync_type: UsbSyncType,
    pub max_packet_size: u16,
    pub interval_exponent: u8,
    pub slot_count: u8,
}

impl UsbEndpointSpec {
    pub fn new(
        address: u8,
        direction: UsbEndpointDirection,
        sync_type: UsbSyncType,
        max_packet_size: u16,
        interval_exponent: u8,
        slot_count: u8,
    ) -> RecoverResult<Self> {
        if max_packet_size == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "max_packet_size",
                reason: String::from("端点最大包长度必须大于 0"),
            });
        }
        if slot_count == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "slot_count",
                reason: String::from("端点通道槽位必须大于 0"),
            });
        }
        Ok(Self {
            address,
            direction,
            sync_type,
            max_packet_size,
            interval_exponent,
            slot_count,
        })
    }

    pub fn is_async_feedback_capable(&self) -> bool {
        self.sync_type == UsbSyncType::Asynchronous
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbClockDomain {
    pub domain_id: u8,
    pub is_internal: bool,
    pub is_programmable: bool,
    pub supported_rates: BTreeSet<u32>,
}

impl UsbClockDomain {
    pub fn new(
        domain_id: u8,
        is_internal: bool,
        is_programmable: bool,
        supported_rates: BTreeSet<u32>,
    ) -> RecoverResult<Self> {
        if supported_rates.is_empty() {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "supported_rates",
                reason: String::from("时钟域必须至少支持一个采样率"),
            });
        }
        for &rate in &supported_rates {
            validate_sample_rate(rate)?;
        }
        Ok(Self {
            domain_id,
            is_internal,
            is_programmable,
            supported_rates,
        })
    }

    pub fn supports_rate(&self, rate: u32) -> bool {
        self.supported_rates.contains(&rate)
    }

    pub fn nearest_rate(&self, target: u32) -> Option<u32> {
        self.supported_rates.iter().copied().min_by_key(|&r| {
            let diff = r.abs_diff(target);
            (diff, u32::MAX - r)
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDeviceFingerprint {
    pub device_id: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub bcd_device: u16,
    pub serial_number: Option<String>,
    pub manufacturer: String,
    pub product_name: String,
    pub bus_topology_path: String,
    pub class_version: UsbAudioClassVersion,
    pub input_channels: u16,
    pub output_channels: u16,
    pub endpoints: Vec<UsbEndpointSpec>,
    pub clock_domains: Vec<UsbClockDomain>,
    pub capability_tags: BTreeSet<String>,
}

impl UsbDeviceFingerprint {
    pub fn validate(&self) -> RecoverResult<()> {
        if self.device_id.trim().is_empty() {
            return Err(HotplugRecoverError::EmptyDeviceIdentifier);
        }
        if self.vendor_id == 0 || self.product_id == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "vendor_id/product_id",
                reason: String::from("USB VID 与 PID 均必须非零"),
            });
        }
        if self.input_channels == 0 && self.output_channels == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "channels",
                reason: String::from("设备至少需要一个输入或输出通道"),
            });
        }
        if self.clock_domains.is_empty() {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "clock_domains",
                reason: String::from("设备指纹必须至少包含一个时钟域"),
            });
        }
        let mut domain_ids = BTreeSet::new();
        for domain in &self.clock_domains {
            if !domain_ids.insert(domain.domain_id) {
                return Err(HotplugRecoverError::InvalidParameter {
                    field: "clock_domains",
                    reason: format!("存在重复时钟域编号：{}", domain.domain_id),
                });
            }
        }
        Ok(())
    }

    pub fn canonical_signature_hash(&self) -> u64 {
        let mut material = String::new();
        material.push_str(&format!(
            "{:04x}:{:04x}:{:04x}:{}",
            self.vendor_id,
            self.product_id,
            self.bcd_device,
            self.class_version.protocol_code()
        ));
        if let Some(serial) = &self.serial_number {
            material.push('|');
            material.push_str(&normalize_token(serial));
        }
        material.push('|');
        material.push_str(&normalize_token(&self.manufacturer));
        material.push('|');
        material.push_str(&normalize_token(&self.product_name));
        material.push('|');
        material.push_str(&format!("{}:{}", self.input_channels, self.output_channels));
        compute_fnv1a_64(material.as_bytes())
    }

    pub fn all_supported_sample_rates(&self) -> BTreeSet<u32> {
        let mut rates = BTreeSet::new();
        for domain in &self.clock_domains {
            for &rate in &domain.supported_rates {
                rates.insert(rate);
            }
        }
        rates
    }

    pub fn has_serial(&self) -> bool {
        self.serial_number
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn normalized_serial(&self) -> Option<String> {
        self.serial_number
            .as_deref()
            .map(normalize_token)
            .filter(|s| !s.is_empty())
    }

    pub fn supports_clock_domain(&self, domain_id: u8) -> bool {
        self.clock_domains.iter().any(|d| d.domain_id == domain_id)
    }

    pub fn find_clock_domain(&self, domain_id: u8) -> Option<&UsbClockDomain> {
        self.clock_domains.iter().find(|d| d.domain_id == domain_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FingerprintMatchTier {
    ExactSerialAndTopology,
    ExactSerialRelocatedPort,
    SameModelAndTopology,
    SameModelDifferentPort,
    CompatibleClassFallback,
    Incompatible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintMatchScore {
    pub candidate_id: String,
    pub tier: FingerprintMatchTier,
    pub total_score: u32,
    pub vid_pid_matched: bool,
    pub serial_matched: bool,
    pub topology_matched: bool,
    pub class_matched: bool,
    pub channel_count_matched: bool,
    pub bcd_matched: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingerprintMatcherConfig {
    pub weight_vid_pid: u32,
    pub weight_serial: u32,
    pub weight_topology: u32,
    pub weight_class_version: u32,
    pub weight_channel_layout: u32,
    pub weight_bcd_device: u32,
    pub weight_capability_tag: u32,
    pub weight_product_name: u32,
    pub minimum_accept_score: u32,
    pub allow_cross_port_serial_match: bool,
    pub allow_same_model_without_serial: bool,
    pub require_exact_channel_count: bool,
}

impl Default for FingerprintMatcherConfig {
    fn default() -> Self {
        Self {
            weight_vid_pid: 350,
            weight_serial: 400,
            weight_topology: 120,
            weight_class_version: 60,
            weight_channel_layout: 90,
            weight_bcd_device: 30,
            weight_capability_tag: 15,
            weight_product_name: 45,
            minimum_accept_score: 400,
            allow_cross_port_serial_match: true,
            allow_same_model_without_serial: true,
            require_exact_channel_count: false,
        }
    }
}

impl FingerprintMatcherConfig {
    pub fn validate(&self) -> RecoverResult<()> {
        if self.weight_vid_pid == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "weight_vid_pid",
                reason: String::from("VID/PID 权重必须大于 0"),
            });
        }
        if self.minimum_accept_score == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "minimum_accept_score",
                reason: String::from("最小接受阈值必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRegistryEntry {
    pub fingerprint: UsbDeviceFingerprint,
    pub last_seen_us: u64,
    pub attach_count: u32,
    pub pinned_preferred: bool,
}

#[derive(Debug, Clone)]
pub struct UsbDeviceMatcher {
    config: FingerprintMatcherConfig,
    registry: BTreeMap<String, DeviceRegistryEntry>,
}

impl UsbDeviceMatcher {
    pub fn new(config: FingerprintMatcherConfig) -> RecoverResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            registry: BTreeMap::new(),
        })
    }

    pub fn register_device(
        &mut self,
        fingerprint: UsbDeviceFingerprint,
        seen_us: u64,
        pinned_preferred: bool,
    ) -> RecoverResult<()> {
        fingerprint.validate()?;
        let id = fingerprint.device_id.clone();
        if self.registry.contains_key(&id) {
            return Err(HotplugRecoverError::DeviceRegistryDuplicate { device_id: id });
        }
        self.registry.insert(
            id,
            DeviceRegistryEntry {
                fingerprint,
                last_seen_us: seen_us,
                attach_count: 1,
                pinned_preferred,
            },
        );
        Ok(())
    }

    pub fn remove_device(&mut self, device_id: &str) -> RecoverResult<DeviceRegistryEntry> {
        self.registry
            .remove(device_id)
            .ok_or_else(|| HotplugRecoverError::DeviceNotFound {
                device_id: device_id.to_string(),
            })
    }

    pub fn registry_len(&self) -> usize {
        self.registry.len()
    }

    pub fn score_candidate(
        &self,
        expected: &UsbDeviceFingerprint,
        candidate: &UsbDeviceFingerprint,
    ) -> FingerprintMatchScore {
        let mut score: u32 = 0;
        let mut reasons = Vec::new();

        let vid_pid_matched = expected.vendor_id == candidate.vendor_id
            && expected.product_id == candidate.product_id;
        if vid_pid_matched {
            score = score.saturating_add(self.config.weight_vid_pid);
            reasons.push(String::from("VID/PID 完全匹配"));
        }

        let exp_serial = expected.normalized_serial();
        let cand_serial = candidate.normalized_serial();
        let serial_matched = match (&exp_serial, &cand_serial) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        };
        if serial_matched {
            score = score.saturating_add(self.config.weight_serial);
            reasons.push(String::from("序列号完全匹配"));
        }

        let topology_matched = !expected.bus_topology_path.trim().is_empty()
            && normalize_token(&expected.bus_topology_path)
                == normalize_token(&candidate.bus_topology_path);
        if topology_matched {
            score = score.saturating_add(self.config.weight_topology);
            reasons.push(String::from("USB 拓扑端口路径一致"));
        }

        let class_matched = expected.class_version == candidate.class_version;
        if class_matched {
            score = score.saturating_add(self.config.weight_class_version);
            reasons.push(format!(
                "音频类协议一致：{}",
                candidate.class_version.label()
            ));
        }

        let channel_count_matched = expected.input_channels == candidate.input_channels
            && expected.output_channels == candidate.output_channels;
        if channel_count_matched {
            score = score.saturating_add(self.config.weight_channel_layout);
            reasons.push(String::from("输入输出通道数量一致"));
        } else if self.config.require_exact_channel_count {
            return FingerprintMatchScore {
                candidate_id: candidate.device_id.clone(),
                tier: FingerprintMatchTier::Incompatible,
                total_score: 0,
                vid_pid_matched,
                serial_matched,
                topology_matched,
                class_matched,
                channel_count_matched,
                bcd_matched: false,
                reasons: vec![String::from("严格通道数校验未通过")],
            };
        }

        let bcd_matched = expected.bcd_device == candidate.bcd_device;
        if bcd_matched && vid_pid_matched {
            score = score.saturating_add(self.config.weight_bcd_device);
            reasons.push(String::from("设备固件修订号一致"));
        }

        if normalize_token(&expected.product_name) == normalize_token(&candidate.product_name)
            && !expected.product_name.trim().is_empty()
        {
            score = score.saturating_add(self.config.weight_product_name);
            reasons.push(String::from("产品名称一致"));
        }

        let common_tags = expected
            .capability_tags
            .intersection(&candidate.capability_tags)
            .count() as u32;
        if common_tags > 0 {
            score =
                score.saturating_add(common_tags.saturating_mul(self.config.weight_capability_tag));
            reasons.push(format!("匹配 {} 个能力标签", common_tags));
        }

        let tier = if vid_pid_matched
            && !serial_matched
            && exp_serial.is_some()
            && cand_serial.is_some()
        {
            FingerprintMatchTier::Incompatible
        } else if serial_matched && vid_pid_matched && topology_matched {
            FingerprintMatchTier::ExactSerialAndTopology
        } else if serial_matched && vid_pid_matched && self.config.allow_cross_port_serial_match {
            FingerprintMatchTier::ExactSerialRelocatedPort
        } else if vid_pid_matched && topology_matched {
            FingerprintMatchTier::SameModelAndTopology
        } else if vid_pid_matched && self.config.allow_same_model_without_serial {
            FingerprintMatchTier::SameModelDifferentPort
        } else if class_matched && score >= self.config.minimum_accept_score {
            FingerprintMatchTier::CompatibleClassFallback
        } else {
            FingerprintMatchTier::Incompatible
        };

        if tier == FingerprintMatchTier::Incompatible {
            score = 0;
        }

        FingerprintMatchScore {
            candidate_id: candidate.device_id.clone(),
            tier,
            total_score: score,
            vid_pid_matched,
            serial_matched,
            topology_matched,
            class_matched,
            channel_count_matched,
            bcd_matched,
            reasons,
        }
    }

    pub fn match_best_candidate(
        &self,
        expected: &UsbDeviceFingerprint,
        candidates: &[UsbDeviceFingerprint],
    ) -> RecoverResult<FingerprintMatchScore> {
        expected.validate()?;
        let mut ranked = Vec::new();
        for candidate in candidates {
            if candidate.validate().is_err() {
                continue;
            }
            let scored = self.score_candidate(expected, candidate);
            if scored.tier != FingerprintMatchTier::Incompatible
                && scored.total_score >= self.config.minimum_accept_score
            {
                ranked.push(scored);
            }
        }
        if ranked.is_empty() {
            return Err(HotplugRecoverError::NoCompatibleDeviceMatch);
        }
        ranked.sort_by(|a, b| {
            a.tier
                .cmp(&b.tier)
                .then_with(|| b.total_score.cmp(&a.total_score))
                .then_with(|| a.candidate_id.cmp(&b.candidate_id))
        });
        if ranked.len() >= 2
            && ranked[0].tier == ranked[1].tier
            && ranked[0].total_score == ranked[1].total_score
        {
            let tie_count = ranked
                .iter()
                .take_while(|item| {
                    item.tier == ranked[0].tier && item.total_score == ranked[0].total_score
                })
                .count();
            return Err(HotplugRecoverError::AmbiguousDeviceMatch {
                candidate_count: tie_count,
            });
        }
        ranked
            .into_iter()
            .next()
            .ok_or(HotplugRecoverError::NoCompatibleDeviceMatch)
    }

    pub fn update_seen_on_reconnect(&mut self, device_id: &str, seen_us: u64) -> RecoverResult<()> {
        let entry = self.registry.get_mut(device_id).ok_or_else(|| {
            HotplugRecoverError::DeviceNotFound {
                device_id: device_id.to_string(),
            }
        })?;
        entry.last_seen_us = seen_us;
        entry.attach_count = entry.attach_count.saturating_add(1);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    Cosine,
    Exponential,
    EqualPower,
}

impl FadeCurveKind {
    pub fn evaluate(self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Cosine => 0.5 - 0.5 * (core::f32::consts::PI * t).cos(),
            Self::Exponential => {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else {
                    t * t * t
                }
            }
            Self::EqualPower => (t * core::f32::consts::FRAC_PI_2).sin(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MuteProtectionConfig {
    pub fade_out_frames: usize,
    pub fade_in_frames: usize,
    pub curve: FadeCurveKind,
    pub hard_clip_limit: f32,
    pub dc_blocker_alpha: f32,
    pub enable_dc_blocker: bool,
    pub subnormal_floor: f32,
}

impl Default for MuteProtectionConfig {
    fn default() -> Self {
        Self {
            fade_out_frames: 256,
            fade_in_frames: 512,
            curve: FadeCurveKind::EqualPower,
            hard_clip_limit: 1.0,
            dc_blocker_alpha: 0.995,
            enable_dc_blocker: true,
            subnormal_floor: 1.0e-20,
        }
    }
}

impl MuteProtectionConfig {
    pub fn validate(&self) -> RecoverResult<()> {
        if self.fade_out_frames == 0 {
            return Err(HotplugRecoverError::MuteGuardConfigInvalid(String::from(
                "淡出保护帧数必须大于 0",
            )));
        }
        if self.fade_in_frames == 0 {
            return Err(HotplugRecoverError::MuteGuardConfigInvalid(String::from(
                "淡入恢复帧数必须大于 0",
            )));
        }
        if !self.hard_clip_limit.is_finite() || self.hard_clip_limit <= 0.0 {
            return Err(HotplugRecoverError::MuteGuardConfigInvalid(String::from(
                "硬限幅阈值必须为有限正数",
            )));
        }
        if !self.dc_blocker_alpha.is_finite()
            || self.dc_blocker_alpha <= 0.0
            || self.dc_blocker_alpha >= 1.0
        {
            return Err(HotplugRecoverError::MuteGuardConfigInvalid(String::from(
                "直流消除系数必须位于 (0, 1) 区间",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteProtectionState {
    PassThrough,
    RampingOut,
    MutedHold,
    RampingIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MuteGuardStats {
    pub sanitized_non_finite_samples: u64,
    pub clamped_peak_samples: u64,
    pub flushed_subnormal_samples: u64,
    pub processed_frames: u64,
    pub completed_fade_outs: u64,
    pub completed_fade_ins: u64,
}

#[derive(Debug, Clone)]
pub struct TransientMuteGuard {
    config: MuteProtectionConfig,
    channels: usize,
    state: MuteProtectionState,
    current_gain: f32,
    ramp_cursor: usize,
    ramp_start_gain: f32,
    dc_prev_in: Vec<f32>,
    dc_prev_out: Vec<f32>,
    stats: MuteGuardStats,
}

impl TransientMuteGuard {
    pub fn new(config: MuteProtectionConfig, channels: usize) -> RecoverResult<Self> {
        config.validate()?;
        validate_channel_count(channels)?;
        Ok(Self {
            config,
            channels,
            state: MuteProtectionState::PassThrough,
            current_gain: 1.0,
            ramp_cursor: 0,
            ramp_start_gain: 1.0,
            dc_prev_in: vec![0.0; channels],
            dc_prev_out: vec![0.0; channels],
            stats: MuteGuardStats::default(),
        })
    }

    pub fn state(&self) -> MuteProtectionState {
        self.state
    }

    pub fn current_gain(&self) -> f32 {
        self.current_gain
    }

    pub fn stats(&self) -> MuteGuardStats {
        self.stats
    }

    pub fn channel_count(&self) -> usize {
        self.channels
    }

    pub fn trigger_disconnect_mute(&mut self) {
        if self.state == MuteProtectionState::MutedHold {
            return;
        }
        self.state = MuteProtectionState::RampingOut;
        self.ramp_cursor = 0;
        self.ramp_start_gain = self.current_gain.clamp(0.0, 1.0);
    }

    pub fn force_muted_hold(&mut self) {
        self.state = MuteProtectionState::MutedHold;
        self.current_gain = 0.0;
        self.ramp_cursor = 0;
        self.ramp_start_gain = 0.0;
        self.reset_dc_history();
    }

    pub fn trigger_reconnect_fade_in(&mut self) {
        self.state = MuteProtectionState::RampingIn;
        self.ramp_cursor = 0;
        self.ramp_start_gain = self.current_gain.clamp(0.0, 1.0);
    }

    pub fn reset_dc_history(&mut self) {
        for sample in &mut self.dc_prev_in {
            *sample = 0.0;
        }
        for sample in &mut self.dc_prev_out {
            *sample = 0.0;
        }
    }

    pub fn resize_channels(&mut self, channels: usize) -> RecoverResult<()> {
        validate_channel_count(channels)?;
        self.channels = channels;
        self.dc_prev_in.resize(channels, 0.0);
        self.dc_prev_out.resize(channels, 0.0);
        self.reset_dc_history();
        Ok(())
    }

    fn next_gain(&mut self) -> f32 {
        match self.state {
            MuteProtectionState::PassThrough => {
                self.current_gain = 1.0;
                1.0
            }
            MuteProtectionState::MutedHold => {
                self.current_gain = 0.0;
                0.0
            }
            MuteProtectionState::RampingOut => {
                self.ramp_cursor = self.ramp_cursor.saturating_add(1);
                let total = self.config.fade_out_frames.max(1);
                let progress = (self.ramp_cursor as f32 / total as f32).clamp(0.0, 1.0);
                let factor = 1.0 - self.config.curve.evaluate(progress);
                self.current_gain = (self.ramp_start_gain * factor).clamp(0.0, 1.0);
                if self.ramp_cursor >= total {
                    self.current_gain = 0.0;
                    self.state = MuteProtectionState::MutedHold;
                    self.stats.completed_fade_outs =
                        self.stats.completed_fade_outs.saturating_add(1);
                    self.reset_dc_history();
                }
                self.current_gain
            }
            MuteProtectionState::RampingIn => {
                self.ramp_cursor = self.ramp_cursor.saturating_add(1);
                let total = self.config.fade_in_frames.max(1);
                let progress = (self.ramp_cursor as f32 / total as f32).clamp(0.0, 1.0);
                let factor = self.config.curve.evaluate(progress);
                self.current_gain =
                    (self.ramp_start_gain + (1.0 - self.ramp_start_gain) * factor).clamp(0.0, 1.0);
                if self.ramp_cursor >= total {
                    self.current_gain = 1.0;
                    self.state = MuteProtectionState::PassThrough;
                    self.stats.completed_fade_ins = self.stats.completed_fade_ins.saturating_add(1);
                }
                self.current_gain
            }
        }
    }

    fn sanitize_and_filter(&mut self, channel: usize, raw: f32, gain: f32) -> f32 {
        let mut x = if raw.is_finite() {
            raw
        } else {
            self.stats.sanitized_non_finite_samples =
                self.stats.sanitized_non_finite_samples.saturating_add(1);
            DEFAULT_NON_FINITE_GUARD
        };
        if self.config.enable_dc_blocker {
            let y = x - self.dc_prev_in[channel]
                + self.config.dc_blocker_alpha * self.dc_prev_out[channel];
            self.dc_prev_in[channel] = x;
            self.dc_prev_out[channel] = if y.is_finite() { y } else { 0.0 };
            x = self.dc_prev_out[channel];
        }
        x *= gain;
        if x.abs() < self.config.subnormal_floor {
            if x != 0.0 {
                self.stats.flushed_subnormal_samples =
                    self.stats.flushed_subnormal_samples.saturating_add(1);
            }
            x = 0.0;
        }
        let limit = self.config.hard_clip_limit;
        if x > limit {
            self.stats.clamped_peak_samples = self.stats.clamped_peak_samples.saturating_add(1);
            limit
        } else if x < -limit {
            self.stats.clamped_peak_samples = self.stats.clamped_peak_samples.saturating_add(1);
            -limit
        } else {
            x
        }
    }

    pub fn process_planar_in_place(&mut self, channels: &mut [Vec<f32>]) -> RecoverResult<()> {
        if channels.len() != self.channels {
            return Err(HotplugRecoverError::ChannelBufferLengthMismatch {
                expected_channels: self.channels,
                actual_channels: channels.len(),
            });
        }
        let frames = channels[0].len();
        for ch in channels.iter() {
            if ch.len() != frames {
                return Err(HotplugRecoverError::FrameCountMismatch {
                    expected_frames: frames,
                    actual_frames: ch.len(),
                });
            }
        }
        for frame_idx in 0..frames {
            let gain = self.next_gain();
            for ch_idx in 0..self.channels {
                let sample = channels[ch_idx][frame_idx];
                channels[ch_idx][frame_idx] = self.sanitize_and_filter(ch_idx, sample, gain);
            }
            self.stats.processed_frames = self.stats.processed_frames.saturating_add(1);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyDriverConfig {
    pub sample_rate: u32,
    pub buffer_frames: usize,
    pub input_channels: usize,
    pub output_channels: usize,
    pub max_fallback_duration_us: u64,
    pub drift_tolerance_ppm: u32,
}

impl Default for DummyDriverConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            buffer_frames: 256,
            input_channels: 2,
            output_channels: 2,
            max_fallback_duration_us: 30_000_000,
            drift_tolerance_ppm: 250,
        }
    }
}

impl DummyDriverConfig {
    pub fn validate(&self) -> RecoverResult<()> {
        validate_sample_rate(self.sample_rate)?;
        validate_buffer_frames(self.buffer_frames)?;
        validate_channel_count(self.input_channels)?;
        validate_channel_count(self.output_channels)?;
        if self.max_fallback_duration_us == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "max_fallback_duration_us",
                reason: String::from("哑驱动兜底最大时长必须大于 0"),
            });
        }
        Ok(())
    }

    pub fn block_duration_us(&self) -> u64 {
        let num = (self.buffer_frames as u128).saturating_mul(1_000_000);
        let den = self.sample_rate as u128;
        (num / den) as u64
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyTransportSnapshot {
    pub timeline_sample: u64,
    pub is_playing: bool,
    pub loop_enabled: bool,
    pub loop_start_sample: u64,
    pub loop_end_sample: u64,
}

impl Default for DummyTransportSnapshot {
    fn default() -> Self {
        Self {
            timeline_sample: 0,
            is_playing: false,
            loop_enabled: false,
            loop_start_sample: 0,
            loop_end_sample: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DummyClockStats {
    pub active: bool,
    pub blocks_processed: u64,
    pub frames_processed: u64,
    pub elapsed_wall_us: u64,
    pub expected_virtual_us: u64,
    pub drift_us: i64,
    pub loop_wraps: u64,
    pub budget_warning_triggered: bool,
}

#[derive(Debug, Clone)]
pub struct DummyAudioFallbackDriver {
    config: DummyDriverConfig,
    active: bool,
    activated_at_us: u64,
    last_wall_us: u64,
    transport: DummyTransportSnapshot,
    stats: DummyClockStats,
}

impl DummyAudioFallbackDriver {
    pub fn new(config: DummyDriverConfig) -> RecoverResult<Self> {
        config.validate()?;
        Ok(Self {
            config,
            active: false,
            activated_at_us: 0,
            last_wall_us: 0,
            transport: DummyTransportSnapshot::default(),
            stats: DummyClockStats::default(),
        })
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn config(&self) -> &DummyDriverConfig {
        &self.config
    }

    pub fn stats(&self) -> DummyClockStats {
        self.stats
    }

    pub fn transport(&self) -> &DummyTransportSnapshot {
        &self.transport
    }

    pub fn activate(
        &mut self,
        now_us: u64,
        transport: DummyTransportSnapshot,
    ) -> RecoverResult<()> {
        if self.active {
            return Err(HotplugRecoverError::DummyDriverAlreadyActive);
        }
        self.active = true;
        self.activated_at_us = now_us;
        self.last_wall_us = now_us;
        self.transport = transport;
        self.stats = DummyClockStats {
            active: true,
            ..DummyClockStats::default()
        };
        Ok(())
    }

    pub fn deactivate(&mut self) -> RecoverResult<DummyTransportSnapshot> {
        if !self.active {
            return Err(HotplugRecoverError::DummyDriverNotActive);
        }
        self.active = false;
        self.stats.active = false;
        Ok(self.transport.clone())
    }

    pub fn reconfigure(&mut self, config: DummyDriverConfig) -> RecoverResult<()> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn advance_block(
        &mut self,
        now_us: u64,
        output_channels: &mut [Vec<f32>],
    ) -> RecoverResult<DummyClockStats> {
        if !self.active {
            return Err(HotplugRecoverError::DummyDriverNotActive);
        }
        if output_channels.len() != self.config.output_channels {
            return Err(HotplugRecoverError::ChannelBufferLengthMismatch {
                expected_channels: self.config.output_channels,
                actual_channels: output_channels.len(),
            });
        }
        let frames = self.config.buffer_frames;
        for ch in output_channels.iter_mut() {
            if ch.len() != frames {
                return Err(HotplugRecoverError::FrameCountMismatch {
                    expected_frames: frames,
                    actual_frames: ch.len(),
                });
            }
            ch.fill(0.0);
        }
        self.advance_internal(now_us, frames)?;
        Ok(self.stats)
    }

    pub fn advance_frames(&mut self, now_us: u64, frames: usize) -> RecoverResult<DummyClockStats> {
        if !self.active {
            return Err(HotplugRecoverError::DummyDriverNotActive);
        }
        validate_buffer_frames(frames)?;
        self.advance_internal(now_us, frames)?;
        Ok(self.stats)
    }

    fn advance_internal(&mut self, now_us: u64, frames: usize) -> RecoverResult<()> {
        let clamped_now = now_us.max(self.last_wall_us);
        self.last_wall_us = clamped_now;
        self.stats.elapsed_wall_us = clamped_now.saturating_sub(self.activated_at_us);
        self.stats.blocks_processed = self.stats.blocks_processed.saturating_add(1);
        self.stats.frames_processed = self.stats.frames_processed.saturating_add(frames as u64);

        let virtual_us = ((self.stats.frames_processed as u128).saturating_mul(1_000_000)
            / self.config.sample_rate as u128) as u64;
        self.stats.expected_virtual_us = virtual_us;
        self.stats.drift_us =
            self.stats.elapsed_wall_us as i64 - self.stats.expected_virtual_us as i64;

        if self.transport.is_playing {
            let mut remaining = frames as u64;
            if self.transport.loop_enabled
                && self.transport.loop_end_sample > self.transport.loop_start_sample
            {
                let span = self.transport.loop_end_sample - self.transport.loop_start_sample;
                while remaining > 0 {
                    if self.transport.timeline_sample >= self.transport.loop_end_sample {
                        self.transport.timeline_sample = self.transport.loop_start_sample;
                        self.stats.loop_wraps = self.stats.loop_wraps.saturating_add(1);
                    }
                    let available = self.transport.loop_end_sample - self.transport.timeline_sample;
                    if remaining < available {
                        self.transport.timeline_sample =
                            self.transport.timeline_sample.saturating_add(remaining);
                        remaining = 0;
                    } else {
                        remaining -= available;
                        self.transport.timeline_sample = self.transport.loop_start_sample;
                        self.stats.loop_wraps = self.stats.loop_wraps.saturating_add(1);
                        if available == 0 && span > 0 {
                            self.transport.timeline_sample = self
                                .transport
                                .loop_start_sample
                                .saturating_add(remaining % span);
                            remaining = 0;
                        }
                    }
                }
            } else {
                self.transport.timeline_sample =
                    self.transport.timeline_sample.saturating_add(remaining);
            }
        }

        if self.stats.elapsed_wall_us >= self.config.max_fallback_duration_us.saturating_mul(8) / 10
        {
            self.stats.budget_warning_triggered = true;
        }
        if self.stats.elapsed_wall_us > self.config.max_fallback_duration_us {
            return Err(HotplugRecoverError::DummyFallbackBudgetExceeded {
                elapsed_us: self.stats.elapsed_wall_us,
                limit_us: self.config.max_fallback_duration_us,
            });
        }
        Ok(())
    }

    pub fn is_drift_within_tolerance(&self) -> bool {
        if self.stats.expected_virtual_us == 0 {
            return true;
        }
        let max_drift = ((self.stats.expected_virtual_us as u128)
            .saturating_mul(self.config.drift_tolerance_ppm as u128)
            / 1_000_000) as i64;
        self.stats.drift_us.abs() <= max_drift.max(1_000)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleFormatKind {
    Int16,
    Int24,
    Int32,
    Float32,
}

impl SampleFormatKind {
    pub fn byte_width(self) -> usize {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Int32 | Self::Float32 => 4,
        }
    }

    pub fn quality_rank(self) -> u8 {
        match self {
            Self::Int16 => 1,
            Self::Int24 => 2,
            Self::Int32 => 3,
            Self::Float32 => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    MainLeft,
    MainRight,
    MonoInput,
    StereoLeft,
    StereoRight,
    HeadphoneLeft,
    HeadphoneRight,
    SendReturn,
    SpdifLeft,
    SpdifRight,
    Auxiliary,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelDescriptor {
    pub index: usize,
    pub direction: ChannelDirection,
    pub role: ChannelRole,
    pub label: String,
    pub stereo_pair_group: Option<u16>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceAudioProfile {
    pub device_id: String,
    pub sample_rate: u32,
    pub buffer_frames: usize,
    pub sample_format: SampleFormatKind,
    pub clock_domain_id: u8,
    pub input_channels: Vec<ChannelDescriptor>,
    pub output_channels: Vec<ChannelDescriptor>,
}

impl DeviceAudioProfile {
    pub fn validate(&self) -> RecoverResult<()> {
        if self.device_id.trim().is_empty() {
            return Err(HotplugRecoverError::EmptyDeviceIdentifier);
        }
        validate_sample_rate(self.sample_rate)?;
        validate_buffer_frames(self.buffer_frames)?;
        if self.input_channels.is_empty() && self.output_channels.is_empty() {
            return Err(HotplugRecoverError::InvalidChannelCount(0));
        }
        let mut in_indices = BTreeSet::new();
        for ch in &self.input_channels {
            if !in_indices.insert(ch.index) {
                return Err(HotplugRecoverError::ChannelMappingConflict {
                    channel_index: ch.index,
                    label: ch.label.clone(),
                });
            }
        }
        let mut out_indices = BTreeSet::new();
        for ch in &self.output_channels {
            if !out_indices.insert(ch.index) {
                return Err(HotplugRecoverError::ChannelMappingConflict {
                    channel_index: ch.index,
                    label: ch.label.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn supported_sample_format_rank(&self) -> u8 {
        self.sample_format.quality_rank()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRateRestorePolicy {
    ExactOnly,
    PreferOriginalThenNearest,
    AllowPriorityList,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredChannelSlot {
    pub direction: ChannelDirection,
    pub original_index: usize,
    pub original_label: String,
    pub target_index: Option<usize>,
    pub target_label: Option<String>,
    pub match_reason: &'static str,
    pub muted_unmapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRemapReport {
    pub negotiated_sample_rate: u32,
    pub negotiated_buffer_frames: usize,
    pub negotiated_format: SampleFormatKind,
    pub sample_rate_changed: bool,
    pub clock_domain_id: u8,
    pub exact_channel_matches: usize,
    pub remapped_channels: usize,
    pub unmapped_muted_channels: usize,
    pub slots: Vec<RestoredChannelSlot>,
}

#[derive(Debug, Clone)]
pub struct AudioProfileRestorer {
    captured_profile: Option<DeviceAudioProfile>,
    policy: SampleRateRestorePolicy,
    priority_rates: Vec<u32>,
}

impl AudioProfileRestorer {
    pub fn new(policy: SampleRateRestorePolicy, priority_rates: Vec<u32>) -> RecoverResult<Self> {
        for &rate in &priority_rates {
            validate_sample_rate(rate)?;
        }
        Ok(Self {
            captured_profile: None,
            policy,
            priority_rates,
        })
    }

    pub fn capture(&mut self, profile: DeviceAudioProfile) -> RecoverResult<()> {
        profile.validate()?;
        self.captured_profile = Some(profile);
        Ok(())
    }

    pub fn captured(&self) -> Option<&DeviceAudioProfile> {
        self.captured_profile.as_ref()
    }

    pub fn negotiate_sample_rate(&self, device: &UsbDeviceFingerprint) -> RecoverResult<u32> {
        let profile = self
            .captured_profile
            .as_ref()
            .ok_or(HotplugRecoverError::ProfileNotCaptured)?;
        let domain = device.find_clock_domain(profile.clock_domain_id).ok_or(
            HotplugRecoverError::ClockDomainMismatch {
                expected_domain: profile.clock_domain_id,
                actual_domain: device
                    .clock_domains
                    .first()
                    .map(|d| d.domain_id)
                    .unwrap_or(0),
            },
        )?;
        if domain.supports_rate(profile.sample_rate) {
            return Ok(profile.sample_rate);
        }
        match self.policy {
            SampleRateRestorePolicy::ExactOnly => {
                Err(HotplugRecoverError::SampleRateNegotiationFailed {
                    requested: profile.sample_rate,
                    candidates: domain.supported_rates.iter().copied().collect(),
                })
            }
            SampleRateRestorePolicy::PreferOriginalThenNearest => domain
                .nearest_rate(profile.sample_rate)
                .ok_or_else(|| HotplugRecoverError::SampleRateNegotiationFailed {
                    requested: profile.sample_rate,
                    candidates: domain.supported_rates.iter().copied().collect(),
                }),
            SampleRateRestorePolicy::AllowPriorityList => {
                for &rate in &self.priority_rates {
                    if domain.supports_rate(rate) {
                        return Ok(rate);
                    }
                }
                domain.nearest_rate(profile.sample_rate).ok_or_else(|| {
                    HotplugRecoverError::SampleRateNegotiationFailed {
                        requested: profile.sample_rate,
                        candidates: domain.supported_rates.iter().copied().collect(),
                    }
                })
            }
        }
    }

    fn remap_direction(
        direction: ChannelDirection,
        original: &[ChannelDescriptor],
        available: &[ChannelDescriptor],
    ) -> (Vec<RestoredChannelSlot>, usize, usize, usize) {
        let mut used_targets = BTreeSet::new();
        let mut slots = Vec::with_capacity(original.len());
        let mut exact_matches = 0usize;
        let mut remapped = 0usize;
        let mut unmapped = 0usize;

        for orig in original {
            let exact_match = available.iter().find(|cand| {
                !used_targets.contains(&cand.index)
                    && cand.index == orig.index
                    && cand.role == orig.role
                    && normalize_token(&cand.label) == normalize_token(&orig.label)
            });
            if let Some(target) = exact_match {
                used_targets.insert(target.index);
                exact_matches += 1;
                slots.push(RestoredChannelSlot {
                    direction,
                    original_index: orig.index,
                    original_label: orig.label.clone(),
                    target_index: Some(target.index),
                    target_label: Some(target.label.clone()),
                    match_reason: "索引、角色与标签完全一致",
                    muted_unmapped: false,
                });
                continue;
            }

            let label_match = available.iter().find(|cand| {
                !used_targets.contains(&cand.index)
                    && normalize_token(&cand.label) == normalize_token(&orig.label)
            });
            if let Some(target) = label_match {
                used_targets.insert(target.index);
                remapped += 1;
                slots.push(RestoredChannelSlot {
                    direction,
                    original_index: orig.index,
                    original_label: orig.label.clone(),
                    target_index: Some(target.index),
                    target_label: Some(target.label.clone()),
                    match_reason: "按通道标签重映射",
                    muted_unmapped: false,
                });
                continue;
            }

            let role_pair_match = available.iter().find(|cand| {
                !used_targets.contains(&cand.index)
                    && cand.role == orig.role
                    && cand.stereo_pair_group == orig.stereo_pair_group
            });
            if let Some(target) = role_pair_match {
                used_targets.insert(target.index);
                remapped += 1;
                slots.push(RestoredChannelSlot {
                    direction,
                    original_index: orig.index,
                    original_label: orig.label.clone(),
                    target_index: Some(target.index),
                    target_label: Some(target.label.clone()),
                    match_reason: "按角色与立体声配对重映射",
                    muted_unmapped: false,
                });
                continue;
            }

            let index_match = available
                .iter()
                .find(|cand| !used_targets.contains(&cand.index) && cand.index == orig.index);
            if let Some(target) = index_match {
                used_targets.insert(target.index);
                remapped += 1;
                slots.push(RestoredChannelSlot {
                    direction,
                    original_index: orig.index,
                    original_label: orig.label.clone(),
                    target_index: Some(target.index),
                    target_label: Some(target.label.clone()),
                    match_reason: "按通道索引回退映射",
                    muted_unmapped: false,
                });
                continue;
            }

            unmapped += 1;
            slots.push(RestoredChannelSlot {
                direction,
                original_index: orig.index,
                original_label: orig.label.clone(),
                target_index: None,
                target_label: None,
                match_reason: "目标设备无对应通道，已自动静音",
                muted_unmapped: true,
            });
        }

        (slots, exact_matches, remapped, unmapped)
    }

    pub fn restore_against_device(
        &self,
        device: &UsbDeviceFingerprint,
        available_inputs: &[ChannelDescriptor],
        available_outputs: &[ChannelDescriptor],
        supported_formats: &[SampleFormatKind],
    ) -> RecoverResult<ChannelRemapReport> {
        let profile = self
            .captured_profile
            .as_ref()
            .ok_or(HotplugRecoverError::ProfileNotCaptured)?;
        let negotiated_rate = self.negotiate_sample_rate(device)?;
        let negotiated_format = if supported_formats.contains(&profile.sample_format) {
            profile.sample_format
        } else {
            supported_formats
                .iter()
                .copied()
                .max_by_key(|fmt_kind| fmt_kind.quality_rank())
                .unwrap_or(SampleFormatKind::Float32)
        };

        let (mut in_slots, in_exact, in_remap, in_unmapped) = Self::remap_direction(
            ChannelDirection::Input,
            &profile.input_channels,
            available_inputs,
        );
        let (mut out_slots, out_exact, out_remap, out_unmapped) = Self::remap_direction(
            ChannelDirection::Output,
            &profile.output_channels,
            available_outputs,
        );
        in_slots.append(&mut out_slots);

        Ok(ChannelRemapReport {
            negotiated_sample_rate: negotiated_rate,
            negotiated_buffer_frames: profile.buffer_frames,
            negotiated_format,
            sample_rate_changed: negotiated_rate != profile.sample_rate,
            clock_domain_id: profile.clock_domain_id,
            exact_channel_matches: in_exact + out_exact,
            remapped_channels: in_remap + out_remap,
            unmapped_muted_channels: in_unmapped + out_unmapped,
            slots: in_slots,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HotplugPhase {
    Connected,
    DisconnectDebouncing,
    MuteRampingOut,
    DummyFallbackActive,
    ReconnectingProbe,
    ProfileRestoring,
    StabilitySoaking,
    RecoveringFadeIn,
    DegradedManualWait,
    FailedTerminal,
}

impl HotplugPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connected => "已连接运行",
            Self::DisconnectDebouncing => "断连去抖确认中",
            Self::MuteRampingOut => "瞬态淡出静音中",
            Self::DummyFallbackActive => "哑驱动兜底运行中",
            Self::ReconnectingProbe => "重连探测中",
            Self::ProfileRestoring => "采样率与通道恢复中",
            Self::StabilitySoaking => "重连稳定性观察中",
            Self::RecoveringFadeIn => "恢复淡入中",
            Self::DegradedManualWait => "降级等待人工重试",
            Self::FailedTerminal => "恢复终止失败",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotplugEventKind {
    DeviceDetached,
    DebounceExpired,
    MuteRampCompleted,
    DeviceAttached,
    ProbeSucceeded,
    ProbeFailed,
    ProbeTimedOut,
    ProfileRestored,
    ProfileRestoreFailed,
    SoakStable,
    SoakInterrupted,
    FadeInCompleted,
    ManualRetryRequested,
    ResetToConnected,
    MaxRetriesReached,
}

impl HotplugEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DeviceDetached => "检测到设备拔出",
            Self::DebounceExpired => "断连去抖超时确认",
            Self::MuteRampCompleted => "淡出静音完成",
            Self::DeviceAttached => "检测到设备接入",
            Self::ProbeSucceeded => "设备探测成功",
            Self::ProbeFailed => "设备探测失败",
            Self::ProbeTimedOut => "设备探测超时",
            Self::ProfileRestored => "配置恢复完成",
            Self::ProfileRestoreFailed => "配置恢复失败",
            Self::SoakStable => "稳定性观察通过",
            Self::SoakInterrupted => "稳定性观察中断",
            Self::FadeInCompleted => "恢复淡入完成",
            Self::ManualRetryRequested => "人工触发重试",
            Self::ResetToConnected => "手动重置为已连接",
            Self::MaxRetriesReached => "达到最大重试上限",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugTransitionRecord {
    pub seq: u64,
    pub timestamp_us: u64,
    pub from_phase: HotplugPhase,
    pub to_phase: HotplugPhase,
    pub event: HotplugEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackoffConfig {
    pub initial_delay_us: u64,
    pub max_delay_us: u64,
    pub multiplier_percent: u32,
    pub jitter_percent: u32,
    pub max_attempts: u32,
    pub debounce_us: u64,
    pub probe_timeout_us: u64,
    pub stability_soak_us: u64,
    pub jitter_seed: u64,
}

impl Default for BackoffConfig {
    fn default() -> Self {
        Self {
            initial_delay_us: 200_000,
            max_delay_us: 8_000_000,
            multiplier_percent: 200,
            jitter_percent: 15,
            max_attempts: 8,
            debounce_us: 50_000,
            probe_timeout_us: 1_500_000,
            stability_soak_us: 500_000,
            jitter_seed: 0x51a9_c3f7_1024_88b1,
        }
    }
}

impl BackoffConfig {
    pub fn validate(&self) -> RecoverResult<()> {
        if self.initial_delay_us == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "initial_delay_us",
                reason: String::from("初始退避延迟必须大于 0"),
            });
        }
        if self.max_delay_us < self.initial_delay_us {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "max_delay_us",
                reason: String::from("最大退避延迟不得小于初始延迟"),
            });
        }
        if self.multiplier_percent < 100 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "multiplier_percent",
                reason: String::from("退避倍增百分比不得低于 100"),
            });
        }
        if self.jitter_percent > 50 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "jitter_percent",
                reason: String::from("退避抖动百分比不得高于 50"),
            });
        }
        if self.max_attempts == 0 {
            return Err(HotplugRecoverError::InvalidParameter {
                field: "max_attempts",
                reason: String::from("最大重试次数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HealthCounters {
    pub disconnect_count: u64,
    pub recovery_success_count: u64,
    pub probe_failure_count: u64,
    pub profile_failure_count: u64,
    pub soak_interrupt_count: u64,
    pub manual_retry_count: u64,
}

#[derive(Debug, Clone)]
pub struct HotplugStateMachine {
    config: BackoffConfig,
    phase: HotplugPhase,
    phase_entered_us: u64,
    attempt_count: u32,
    next_retry_due_us: u64,
    lcg_state: u64,
    audit_seq: u64,
    audit_log: Vec<HotplugTransitionRecord>,
    counters: HealthCounters,
}

impl HotplugStateMachine {
    pub fn new(config: BackoffConfig, initial_us: u64) -> RecoverResult<Self> {
        config.validate()?;
        Ok(Self {
            lcg_state: config.jitter_seed,
            config,
            phase: HotplugPhase::Connected,
            phase_entered_us: initial_us,
            attempt_count: 0,
            next_retry_due_us: initial_us,
            audit_seq: 0,
            audit_log: Vec::new(),
            counters: HealthCounters::default(),
        })
    }

    pub fn phase(&self) -> HotplugPhase {
        self.phase
    }

    pub fn attempt_count(&self) -> u32 {
        self.attempt_count
    }

    pub fn next_retry_due_us(&self) -> u64 {
        self.next_retry_due_us
    }

    pub fn counters(&self) -> HealthCounters {
        self.counters
    }

    pub fn audit_log(&self) -> &[HotplugTransitionRecord] {
        &self.audit_log
    }

    pub fn config(&self) -> &BackoffConfig {
        &self.config
    }

    fn next_jitter_delay(&mut self, base_delay_us: u64) -> u64 {
        if self.config.jitter_percent == 0 {
            return base_delay_us;
        }
        self.lcg_state = self
            .lcg_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let spread =
            (base_delay_us as u128).saturating_mul(self.config.jitter_percent as u128) / 100;
        let span = spread.saturating_mul(2).saturating_add(1);
        let offset = (self.lcg_state as u128) % span;
        let adjusted = (base_delay_us as i128) + (offset as i128) - (spread as i128);
        adjusted.clamp(1, self.config.max_delay_us as i128) as u64
    }

    pub fn compute_backoff_delay_us(&mut self, attempt: u32) -> u64 {
        let mut delay = self.config.initial_delay_us;
        let steps = attempt.saturating_sub(1);
        for _ in 0..steps {
            let scaled =
                (delay as u128).saturating_mul(self.config.multiplier_percent as u128) / 100;
            delay = scaled.min(self.config.max_delay_us as u128) as u64;
            if delay >= self.config.max_delay_us {
                break;
            }
        }
        self.next_jitter_delay(delay)
    }

    fn record_transition(
        &mut self,
        now_us: u64,
        to_phase: HotplugPhase,
        event: HotplugEventKind,
        detail: String,
    ) {
        let from_phase = self.phase;
        self.phase = to_phase;
        self.phase_entered_us = now_us;
        self.audit_seq = self.audit_seq.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_RECORDS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(HotplugTransitionRecord {
            seq: self.audit_seq,
            timestamp_us: now_us,
            from_phase,
            to_phase,
            event,
            detail,
        });
    }

    pub fn schedule_retry_or_exhaust(&mut self, now_us: u64, reason: &str) -> HotplugPhase {
        self.attempt_count = self.attempt_count.saturating_add(1);
        if self.attempt_count >= self.config.max_attempts {
            self.next_retry_due_us = now_us;
            self.record_transition(
                now_us,
                HotplugPhase::DegradedManualWait,
                HotplugEventKind::MaxRetriesReached,
                format!(
                    "{}，已达到最大重试次数 {}，进入人工等待状态",
                    reason, self.config.max_attempts
                ),
            );
            return HotplugPhase::DegradedManualWait;
        }
        let delay = self.compute_backoff_delay_us(self.attempt_count);
        self.next_retry_due_us = now_us.saturating_add(delay);
        self.record_transition(
            now_us,
            HotplugPhase::DummyFallbackActive,
            HotplugEventKind::ProbeFailed,
            format!(
                "{}，第 {} 次失败，退避 {} 微秒后重试",
                reason, self.attempt_count, delay
            ),
        );
        HotplugPhase::DummyFallbackActive
    }

    pub fn apply_event(
        &mut self,
        event: HotplugEventKind,
        now_us: u64,
        detail: &str,
    ) -> RecoverResult<HotplugPhase> {
        let next = match (self.phase, event) {
            (HotplugPhase::Connected, HotplugEventKind::DeviceDetached) => {
                self.counters.disconnect_count = self.counters.disconnect_count.saturating_add(1);
                self.record_transition(
                    now_us,
                    HotplugPhase::DisconnectDebouncing,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::DisconnectDebouncing, HotplugEventKind::DeviceAttached) => {
                self.record_transition(now_us, HotplugPhase::Connected, event, detail.to_string());
                self.phase
            }
            (HotplugPhase::DisconnectDebouncing, HotplugEventKind::DebounceExpired) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::MuteRampingOut,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::MuteRampingOut, HotplugEventKind::MuteRampCompleted) => {
                self.next_retry_due_us = now_us.saturating_add(self.config.initial_delay_us);
                self.record_transition(
                    now_us,
                    HotplugPhase::DummyFallbackActive,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::DummyFallbackActive, HotplugEventKind::DeviceAttached) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::ReconnectingProbe,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::ReconnectingProbe, HotplugEventKind::ProbeSucceeded) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::ProfileRestoring,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::ReconnectingProbe, HotplugEventKind::ProbeFailed)
            | (HotplugPhase::ReconnectingProbe, HotplugEventKind::ProbeTimedOut) => {
                self.counters.probe_failure_count =
                    self.counters.probe_failure_count.saturating_add(1);
                self.schedule_retry_or_exhaust(now_us, detail)
            }
            (HotplugPhase::ProfileRestoring, HotplugEventKind::ProfileRestored) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::StabilitySoaking,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::ProfileRestoring, HotplugEventKind::ProfileRestoreFailed) => {
                self.counters.profile_failure_count =
                    self.counters.profile_failure_count.saturating_add(1);
                self.schedule_retry_or_exhaust(now_us, detail)
            }
            (HotplugPhase::StabilitySoaking, HotplugEventKind::SoakStable) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::RecoveringFadeIn,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::StabilitySoaking, HotplugEventKind::SoakInterrupted)
            | (HotplugPhase::StabilitySoaking, HotplugEventKind::DeviceDetached) => {
                self.counters.soak_interrupt_count =
                    self.counters.soak_interrupt_count.saturating_add(1);
                self.schedule_retry_or_exhaust(now_us, detail)
            }
            (HotplugPhase::RecoveringFadeIn, HotplugEventKind::FadeInCompleted) => {
                self.attempt_count = 0;
                self.counters.recovery_success_count =
                    self.counters.recovery_success_count.saturating_add(1);
                self.record_transition(now_us, HotplugPhase::Connected, event, detail.to_string());
                self.phase
            }
            (HotplugPhase::RecoveringFadeIn, HotplugEventKind::DeviceDetached) => {
                self.counters.disconnect_count = self.counters.disconnect_count.saturating_add(1);
                self.record_transition(
                    now_us,
                    HotplugPhase::MuteRampingOut,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::DegradedManualWait, HotplugEventKind::ManualRetryRequested) => {
                self.counters.manual_retry_count =
                    self.counters.manual_retry_count.saturating_add(1);
                self.attempt_count = 0;
                self.record_transition(
                    now_us,
                    HotplugPhase::ReconnectingProbe,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (HotplugPhase::DegradedManualWait, HotplugEventKind::MaxRetriesReached) => {
                self.record_transition(
                    now_us,
                    HotplugPhase::FailedTerminal,
                    event,
                    detail.to_string(),
                );
                self.phase
            }
            (_, HotplugEventKind::ResetToConnected) => {
                self.attempt_count = 0;
                self.record_transition(now_us, HotplugPhase::Connected, event, detail.to_string());
                self.phase
            }
            _ => {
                return Err(HotplugRecoverError::IllegalStateTransition {
                    from: self.phase.label().to_string(),
                    event: event.label().to_string(),
                });
            }
        };
        Ok(next)
    }

    pub fn is_timer_expired(&self, now_us: u64) -> Option<HotplugEventKind> {
        let elapsed = now_us.saturating_sub(self.phase_entered_us);
        match self.phase {
            HotplugPhase::DisconnectDebouncing if elapsed >= self.config.debounce_us => {
                Some(HotplugEventKind::DebounceExpired)
            }
            HotplugPhase::ReconnectingProbe if elapsed >= self.config.probe_timeout_us => {
                Some(HotplugEventKind::ProbeTimedOut)
            }
            HotplugPhase::StabilitySoaking if elapsed >= self.config.stability_soak_us => {
                Some(HotplugEventKind::SoakStable)
            }
            _ => None,
        }
    }

    pub fn is_retry_due(&self, now_us: u64) -> bool {
        self.phase == HotplugPhase::DummyFallbackActive && now_us >= self.next_retry_due_us
    }

    pub fn drain_audit_records(&mut self) -> Vec<HotplugTransitionRecord> {
        core::mem::take(&mut self.audit_log)
    }
}

#[derive(Debug, Clone)]
pub struct HotplugCoordinatorConfig {
    pub matcher: FingerprintMatcherConfig,
    pub mute: MuteProtectionConfig,
    pub dummy: DummyDriverConfig,
    pub backoff: BackoffConfig,
    pub sample_rate_policy: SampleRateRestorePolicy,
    pub priority_rates: Vec<u32>,
}

impl Default for HotplugCoordinatorConfig {
    fn default() -> Self {
        Self {
            matcher: FingerprintMatcherConfig::default(),
            mute: MuteProtectionConfig::default(),
            dummy: DummyDriverConfig::default(),
            backoff: BackoffConfig::default(),
            sample_rate_policy: SampleRateRestorePolicy::PreferOriginalThenNearest,
            priority_rates: vec![48_000, 44_100, 96_000],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugCycleOutcome {
    pub phase: HotplugPhase,
    pub matched_device_id: Option<String>,
    pub match_tier: Option<FingerprintMatchTier>,
    pub remap_report: Option<ChannelRemapReport>,
    pub dummy_active: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HotplugDiagnosticsSnapshot {
    pub phase: HotplugPhase,
    pub bound_device_id: Option<String>,
    pub mute_state: MuteProtectionState,
    pub mute_gain: f32,
    pub dummy_stats: DummyClockStats,
    pub attempt_count: u32,
    pub next_retry_due_us: u64,
    pub counters: HealthCounters,
    pub audit_record_count: usize,
}

#[derive(Debug, Clone)]
pub struct UsbHotplugRecoveryCoordinator {
    matcher: UsbDeviceMatcher,
    mute_guard: TransientMuteGuard,
    dummy_driver: DummyAudioFallbackDriver,
    restorer: AudioProfileRestorer,
    state_machine: HotplugStateMachine,
    bound_fingerprint: Option<UsbDeviceFingerprint>,
    last_remap_report: Option<ChannelRemapReport>,
}

impl UsbHotplugRecoveryCoordinator {
    pub fn new(config: HotplugCoordinatorConfig, initial_us: u64) -> RecoverResult<Self> {
        let matcher = UsbDeviceMatcher::new(config.matcher)?;
        let mute_guard = TransientMuteGuard::new(config.mute, config.dummy.output_channels)?;
        let dummy_driver = DummyAudioFallbackDriver::new(config.dummy)?;
        let restorer = AudioProfileRestorer::new(config.sample_rate_policy, config.priority_rates)?;
        let state_machine = HotplugStateMachine::new(config.backoff, initial_us)?;
        Ok(Self {
            matcher,
            mute_guard,
            dummy_driver,
            restorer,
            state_machine,
            bound_fingerprint: None,
            last_remap_report: None,
        })
    }

    pub fn bind_initial_device(
        &mut self,
        fingerprint: UsbDeviceFingerprint,
        profile: DeviceAudioProfile,
        now_us: u64,
    ) -> RecoverResult<()> {
        fingerprint.validate()?;
        profile.validate()?;
        self.matcher
            .register_device(fingerprint.clone(), now_us, true)?;
        self.restorer.capture(profile.clone())?;
        self.mute_guard
            .resize_channels(profile.output_channels.len().max(1))?;
        let mut dummy_cfg = self.dummy_driver.config().clone();
        dummy_cfg.sample_rate = profile.sample_rate;
        dummy_cfg.buffer_frames = profile.buffer_frames;
        dummy_cfg.input_channels = profile.input_channels.len().max(1);
        dummy_cfg.output_channels = profile.output_channels.len().max(1);
        self.dummy_driver.reconfigure(dummy_cfg)?;
        self.bound_fingerprint = Some(fingerprint);
        Ok(())
    }

    pub fn on_device_removed(&mut self, now_us: u64) -> RecoverResult<HotplugCycleOutcome> {
        let phase = self.state_machine.apply_event(
            HotplugEventKind::DeviceDetached,
            now_us,
            "USB 声卡热拔出检测",
        )?;
        Ok(HotplugCycleOutcome {
            phase,
            matched_device_id: None,
            match_tier: None,
            remap_report: None,
            dummy_active: self.dummy_driver.is_active(),
            note: String::from("已进入断连去抖窗口"),
        })
    }

    pub fn tick_time_us(
        &mut self,
        now_us: u64,
        transport: DummyTransportSnapshot,
    ) -> RecoverResult<HotplugCycleOutcome> {
        if let Some(event) = self.state_machine.is_timer_expired(now_us) {
            let detail = match event {
                HotplugEventKind::DebounceExpired => "断连去抖完成，启动淡出静音",
                HotplugEventKind::ProbeTimedOut => "重连探测超时，退回哑驱动",
                HotplugEventKind::SoakStable => "稳定性观察完成，准备恢复淡入",
                _ => "定时器事件触发",
            };
            let phase = self.state_machine.apply_event(event, now_us, detail)?;
            if phase == HotplugPhase::MuteRampingOut {
                self.mute_guard.trigger_disconnect_mute();
            } else if phase == HotplugPhase::RecoveringFadeIn {
                if self.dummy_driver.is_active() {
                    let _ = self.dummy_driver.deactivate()?;
                }
                self.mute_guard.trigger_reconnect_fade_in();
            } else if phase == HotplugPhase::DummyFallbackActive && !self.dummy_driver.is_active() {
                self.dummy_driver.activate(now_us, transport)?;
            }
            return Ok(HotplugCycleOutcome {
                phase,
                matched_device_id: self.bound_fingerprint.as_ref().map(|d| d.device_id.clone()),
                match_tier: None,
                remap_report: self.last_remap_report.clone(),
                dummy_active: self.dummy_driver.is_active(),
                note: detail.to_string(),
            });
        }
        Ok(HotplugCycleOutcome {
            phase: self.state_machine.phase(),
            matched_device_id: self.bound_fingerprint.as_ref().map(|d| d.device_id.clone()),
            match_tier: None,
            remap_report: self.last_remap_report.clone(),
            dummy_active: self.dummy_driver.is_active(),
            note: String::from("无到期定时器事件"),
        })
    }

    pub fn process_audio_block(
        &mut self,
        now_us: u64,
        output_channels: &mut [Vec<f32>],
        transport: DummyTransportSnapshot,
    ) -> RecoverResult<HotplugPhase> {
        match self.state_machine.phase() {
            HotplugPhase::MuteRampingOut => {
                self.mute_guard.process_planar_in_place(output_channels)?;
                if self.mute_guard.state() == MuteProtectionState::MutedHold {
                    self.state_machine.apply_event(
                        HotplugEventKind::MuteRampCompleted,
                        now_us,
                        "瞬态淡出静音完成，切换至哑驱动兜底",
                    )?;
                    if !self.dummy_driver.is_active() {
                        self.dummy_driver.activate(now_us, transport)?;
                    }
                }
            }
            HotplugPhase::DummyFallbackActive
            | HotplugPhase::ReconnectingProbe
            | HotplugPhase::ProfileRestoring
            | HotplugPhase::DegradedManualWait => {
                if self.dummy_driver.is_active() {
                    let _ = self.dummy_driver.advance_block(now_us, output_channels)?;
                } else {
                    for ch in output_channels.iter_mut() {
                        ch.fill(0.0);
                    }
                }
            }
            HotplugPhase::RecoveringFadeIn => {
                self.mute_guard.process_planar_in_place(output_channels)?;
                if self.mute_guard.state() == MuteProtectionState::PassThrough {
                    self.state_machine.apply_event(
                        HotplugEventKind::FadeInCompleted,
                        now_us,
                        "恢复淡入完成，已无故障回到正常连接状态",
                    )?;
                }
            }
            _ => {
                self.mute_guard.process_planar_in_place(output_channels)?;
            }
        }
        Ok(self.state_machine.phase())
    }

    pub fn on_device_attached(
        &mut self,
        now_us: u64,
        candidates: &[UsbDeviceFingerprint],
        available_inputs: &[ChannelDescriptor],
        available_outputs: &[ChannelDescriptor],
        supported_formats: &[SampleFormatKind],
    ) -> RecoverResult<HotplugCycleOutcome> {
        if self.state_machine.phase() == HotplugPhase::DisconnectDebouncing {
            let phase = self.state_machine.apply_event(
                HotplugEventKind::DeviceAttached,
                now_us,
                "去抖窗口内设备重新连接，取消断连流程",
            )?;
            return Ok(HotplugCycleOutcome {
                phase,
                matched_device_id: self.bound_fingerprint.as_ref().map(|d| d.device_id.clone()),
                match_tier: Some(FingerprintMatchTier::ExactSerialAndTopology),
                remap_report: None,
                dummy_active: self.dummy_driver.is_active(),
                note: String::from("瞬断已吸收，未触发哑驱动切换"),
            });
        }

        if self.state_machine.phase() == HotplugPhase::DummyFallbackActive {
            self.state_machine.apply_event(
                HotplugEventKind::DeviceAttached,
                now_us,
                "检测到候选 USB 声卡接入，进入重连探测",
            )?;
        }

        let expected = match &self.bound_fingerprint {
            Some(fp) => fp.clone(),
            None => return Err(HotplugRecoverError::ProfileNotCaptured),
        };

        let match_score = match self.matcher.match_best_candidate(&expected, candidates) {
            Ok(score) => score,
            Err(err) => {
                let phase = self.state_machine.apply_event(
                    HotplugEventKind::ProbeFailed,
                    now_us,
                    &err.to_string(),
                )?;
                return Ok(HotplugCycleOutcome {
                    phase,
                    matched_device_id: None,
                    match_tier: None,
                    remap_report: None,
                    dummy_active: self.dummy_driver.is_active(),
                    note: err.to_string(),
                });
            }
        };

        let matched_fp = candidates
            .iter()
            .find(|c| c.device_id == match_score.candidate_id)
            .ok_or_else(|| HotplugRecoverError::DeviceNotFound {
                device_id: match_score.candidate_id.clone(),
            })?;

        self.state_machine.apply_event(
            HotplugEventKind::ProbeSucceeded,
            now_us,
            &format!("设备指纹匹配成功：{}", matched_fp.device_id),
        )?;

        let remap_report = match self.restorer.restore_against_device(
            matched_fp,
            available_inputs,
            available_outputs,
            supported_formats,
        ) {
            Ok(report) => report,
            Err(err) => {
                let phase = self.state_machine.apply_event(
                    HotplugEventKind::ProfileRestoreFailed,
                    now_us,
                    &err.to_string(),
                )?;
                return Ok(HotplugCycleOutcome {
                    phase,
                    matched_device_id: Some(matched_fp.device_id.clone()),
                    match_tier: Some(match_score.tier),
                    remap_report: None,
                    dummy_active: self.dummy_driver.is_active(),
                    note: err.to_string(),
                });
            }
        };

        if self
            .matcher
            .update_seen_on_reconnect(&matched_fp.device_id, now_us)
            .is_err()
        {
            self.matcher
                .register_device(matched_fp.clone(), now_us, false)?;
        }
        self.bound_fingerprint = Some(matched_fp.clone());
        self.last_remap_report = Some(remap_report.clone());

        let phase = self.state_machine.apply_event(
            HotplugEventKind::ProfileRestored,
            now_us,
            "采样率与通道映射已恢复，进入稳定性观察期",
        )?;

        Ok(HotplugCycleOutcome {
            phase,
            matched_device_id: Some(matched_fp.device_id.clone()),
            match_tier: Some(match_score.tier),
            remap_report: Some(remap_report),
            dummy_active: self.dummy_driver.is_active(),
            note: String::from("已恢复设备配置，等待稳定性观察期通过"),
        })
    }

    pub fn trigger_manual_retry(&mut self, now_us: u64) -> RecoverResult<HotplugPhase> {
        self.state_machine.apply_event(
            HotplugEventKind::ManualRetryRequested,
            now_us,
            "用户手动发起 USB 声卡重连重试",
        )
    }

    pub fn force_mute_hold(&mut self) {
        self.mute_guard.force_muted_hold();
    }

    pub fn diagnostics_snapshot(&self) -> HotplugDiagnosticsSnapshot {
        HotplugDiagnosticsSnapshot {
            phase: self.state_machine.phase(),
            bound_device_id: self.bound_fingerprint.as_ref().map(|d| d.device_id.clone()),
            mute_state: self.mute_guard.state(),
            mute_gain: self.mute_guard.current_gain(),
            dummy_stats: self.dummy_driver.stats(),
            attempt_count: self.state_machine.attempt_count(),
            next_retry_due_us: self.state_machine.next_retry_due_us(),
            counters: self.state_machine.counters(),
            audit_record_count: self.state_machine.audit_log().len(),
        }
    }

    pub fn drain_audit_events(&mut self) -> Vec<HotplugTransitionRecord> {
        self.state_machine.drain_audit_records()
    }
}

#[cfg(test)]
mod tests;
