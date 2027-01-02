use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const SHM_MAGIC_TAG: u64 = 0x5542_4441_5753_484D;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_CACHE_LINE_BYTES: usize = 64;
const MAX_SLOT_COUNT: usize = 64;
const MIN_SLOT_COUNT: usize = 2;
const MAX_CHANNELS: u16 = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BLOCK_FRAMES: u32 = 16;
const MAX_BLOCK_FRAMES: u32 = 8_192;
const HEARTBEAT_REGION_MIN_BYTES: usize = 128;
const MAX_DIAGNOSTIC_LOG_LEN: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShmIpcError {
    InvalidLayoutParam {
        field: String,
        reason: String,
    },
    InvalidProtocolVersion {
        detail: String,
    },
    HandshakeRejected {
        detail: String,
    },
    IncompatibleProtocol {
        detail: String,
    },
    EpochMismatch {
        active_epoch: u64,
        received_epoch: u64,
    },
    FrameSequenceViolation {
        target_seq: u64,
        received_seq: u64,
        detail: String,
    },
    SlotIndexOutOfBounds {
        slot_index: usize,
        slot_count: usize,
    },
    SlotNotReady {
        slot_index: usize,
        state: SlotState,
    },
    InvalidStateTransition {
        from: SandboxLifecycleState,
        action: String,
    },
    InvalidBudgetConfig {
        detail: String,
    },
    InvalidWatchdogConfig {
        detail: String,
    },
}

impl fmt::Display for ShmIpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLayoutParam { field, reason } => {
                write!(f, "共享内存布局参数无效（{field}）：{reason}")
            }
            Self::InvalidProtocolVersion { detail } => {
                write!(f, "协议版本号非法：{detail}")
            }
            Self::HandshakeRejected { detail } => {
                write!(f, "沙盒握手被拒绝：{detail}")
            }
            Self::IncompatibleProtocol { detail } => {
                write!(f, "宿主与沙盒协议版本不兼容：{detail}")
            }
            Self::EpochMismatch {
                active_epoch,
                received_epoch,
            } => {
                write!(
                    f,
                    "会话纪元不匹配：当前生效纪元为 {active_epoch}，收到纪元为 {received_epoch}"
                )
            }
            Self::FrameSequenceViolation {
                target_seq,
                received_seq,
                detail,
            } => {
                write!(
                    f,
                    "音频帧序列号校验失败：目标序号 {target_seq}，收到序号 {received_seq}（{detail}）"
                )
            }
            Self::SlotIndexOutOfBounds {
                slot_index,
                slot_count,
            } => {
                write!(
                    f,
                    "共享内存槽位索引越界：索引 {slot_index} 超出总槽位数 {slot_count}"
                )
            }
            Self::SlotNotReady { slot_index, state } => {
                write!(
                    f,
                    "共享内存槽位 {slot_index} 当前状态不可用：{}",
                    state.label_zh()
                )
            }
            Self::InvalidStateTransition { from, action } => {
                write!(
                    f,
                    "沙盒生命周期状态转换非法：无法从「{}」执行「{action}」",
                    from.label_zh()
                )
            }
            Self::InvalidBudgetConfig { detail } => {
                write!(f, "截止时间预算配置非法：{detail}")
            }
            Self::InvalidWatchdogConfig { detail } => {
                write!(f, "看门狗与退避配置非法：{detail}")
            }
        }
    }
}

impl Error for ShmIpcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "告警",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub timestamp_us: u64,
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtocolVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

impl ProtocolVersion {
    pub fn new(major: u16, minor: u16, patch: u16) -> Result<Self, ShmIpcError> {
        if major == 0 && minor == 0 && patch == 0 {
            return Err(ShmIpcError::InvalidProtocolVersion {
                detail: String::from("主、次、修订版本号不能全部为零"),
            });
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    pub fn current_default() -> Self {
        Self {
            major: 1,
            minor: 2,
            patch: 0,
        }
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtocolCapability {
    DuplexAudioRing,
    WatchdogHeartbeat,
    InlineParameterDelta,
    MidiEventLane,
    ZeroCopyAligned64,
    LatencyCompensationReport,
    TailFlushControl,
    CrashDumpRing,
}

impl ProtocolCapability {
    pub fn code_id(self) -> u8 {
        match self {
            Self::DuplexAudioRing => 1,
            Self::WatchdogHeartbeat => 2,
            Self::InlineParameterDelta => 3,
            Self::MidiEventLane => 4,
            Self::ZeroCopyAligned64 => 5,
            Self::LatencyCompensationReport => 6,
            Self::TailFlushControl => 7,
            Self::CrashDumpRing => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DuplexAudioRing => "双工音频环形缓冲区",
            Self::WatchdogHeartbeat => "看门狗心跳帧通道",
            Self::InlineParameterDelta => "内联参数增量同步",
            Self::MidiEventLane => "实时 MIDI 事件通道",
            Self::ZeroCopyAligned64 => "64 字节缓存行零拷贝对齐",
            Self::LatencyCompensationReport => "插件延迟补偿上报",
            Self::TailFlushControl => "尾音冲刷控制帧",
            Self::CrashDumpRing => "沙盒崩溃快照环形日志",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolDescriptor {
    pub version: ProtocolVersion,
    pub layout_revision: u16,
    pub pointer_width_bits: u8,
    pub cache_line_bytes: usize,
    pub required_capabilities: BTreeSet<ProtocolCapability>,
    pub optional_capabilities: BTreeSet<ProtocolCapability>,
}

impl ProtocolDescriptor {
    pub fn all_supported_capabilities(&self) -> BTreeSet<ProtocolCapability> {
        let mut merged = self.required_capabilities.clone();
        for cap in &self.optional_capabilities {
            merged.insert(*cap);
        }
        merged
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompatibilityLevel {
    FullCompatible,
    BackwardCompatibleDegraded,
    Incompatible,
}

impl CompatibilityLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullCompatible => "完全兼容",
            Self::BackwardCompatibleDegraded => "向后兼容（部分能力降级）",
            Self::Incompatible => "不兼容（拒绝握手）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityAuditReport {
    pub level: CompatibilityLevel,
    pub negotiated_version: Option<ProtocolVersion>,
    pub negotiated_capabilities: BTreeSet<ProtocolCapability>,
    pub missing_required_capabilities: BTreeSet<ProtocolCapability>,
    pub downgraded_optional_capabilities: BTreeSet<ProtocolCapability>,
    pub findings: Vec<String>,
    pub audit_fingerprint_fnv64: u64,
}

pub struct ProtocolCompatibilityAuditor;

impl ProtocolCompatibilityAuditor {
    pub fn audit(
        host: &ProtocolDescriptor,
        sandbox: &ProtocolDescriptor,
    ) -> CompatibilityAuditReport {
        let mut findings = Vec::new();
        let mut incompatible = false;
        let mut degraded = false;

        if host.version.major != sandbox.version.major {
            incompatible = true;
            findings.push(format!(
                "主版本号不匹配：宿主版本 {} 与沙盒版本 {} 存在破坏性协议边界",
                host.version, sandbox.version
            ));
        }

        if host.pointer_width_bits != sandbox.pointer_width_bits {
            incompatible = true;
            findings.push(format!(
                "进程指针位宽不一致：宿主 {} 位，沙盒 {} 位，禁止共享内存结构体直接映射",
                host.pointer_width_bits, sandbox.pointer_width_bits
            ));
        }

        if host.layout_revision != sandbox.layout_revision {
            incompatible = true;
            findings.push(format!(
                "共享内存头布局修订号不一致：宿主修订 {}，沙盒修订 {}",
                host.layout_revision, sandbox.layout_revision
            ));
        }

        if host.cache_line_bytes < MIN_CACHE_LINE_BYTES
            || sandbox.cache_line_bytes < MIN_CACHE_LINE_BYTES
            || !host.cache_line_bytes.is_power_of_two()
            || !sandbox.cache_line_bytes.is_power_of_two()
        {
            incompatible = true;
            findings.push(format!(
                "缓存行对齐字节数非法：宿主 {} 字节，沙盒 {} 字节（须为不小于 64 的 2 的幂）",
                host.cache_line_bytes, sandbox.cache_line_bytes
            ));
        } else if host.cache_line_bytes != sandbox.cache_line_bytes {
            degraded = true;
            findings.push(format!(
                "缓存行对齐字节数存在差异（宿主 {} 字节，沙盒 {} 字节），需按较大值执行步长对齐",
                host.cache_line_bytes, sandbox.cache_line_bytes
            ));
        }

        let host_all = host.all_supported_capabilities();
        let sandbox_all = sandbox.all_supported_capabilities();

        let mut missing_required = BTreeSet::new();
        for cap in &host.required_capabilities {
            if !sandbox_all.contains(cap) {
                missing_required.insert(*cap);
                findings.push(format!("沙盒缺少宿主必需协议能力：{}", cap.label_zh()));
            }
        }
        for cap in &sandbox.required_capabilities {
            if !host_all.contains(cap) {
                missing_required.insert(*cap);
                findings.push(format!("宿主缺少沙盒必需协议能力：{}", cap.label_zh()));
            }
        }
        if !missing_required.is_empty() {
            incompatible = true;
        }

        let mut negotiated_capabilities = BTreeSet::new();
        for cap in &host_all {
            if sandbox_all.contains(cap) {
                negotiated_capabilities.insert(*cap);
            }
        }

        let mut downgraded_optional = BTreeSet::new();
        for cap in &host.optional_capabilities {
            if !sandbox_all.contains(cap) {
                downgraded_optional.insert(*cap);
                degraded = true;
                findings.push(format!(
                    "可选能力「{}」未获沙盒支持，已协商降级关闭",
                    cap.label_zh()
                ));
            }
        }
        for cap in &sandbox.optional_capabilities {
            if !host_all.contains(cap) {
                downgraded_optional.insert(*cap);
                degraded = true;
                findings.push(format!(
                    "沙盒可选能力「{}」未获宿主支持，已协商降级关闭",
                    cap.label_zh()
                ));
            }
        }

        let negotiated_version = if incompatible {
            None
        } else {
            let negotiated_minor = host.version.minor.min(sandbox.version.minor);
            let negotiated_patch = if host.version.minor == sandbox.version.minor {
                host.version.patch.min(sandbox.version.patch)
            } else if host.version.minor < sandbox.version.minor {
                host.version.patch
            } else {
                sandbox.version.patch
            };
            if host.version.minor != sandbox.version.minor {
                degraded = true;
                findings.push(format!(
                    "次版本号存在跨版本协商：宿主 {} 与沙盒 {} 已对齐至共同次版本 {}.{}.{}",
                    host.version,
                    sandbox.version,
                    host.version.major,
                    negotiated_minor,
                    negotiated_patch
                ));
            }
            Some(ProtocolVersion {
                major: host.version.major,
                minor: negotiated_minor,
                patch: negotiated_patch,
            })
        };

        let level = if incompatible {
            CompatibilityLevel::Incompatible
        } else if degraded {
            CompatibilityLevel::BackwardCompatibleDegraded
        } else {
            findings.push(String::from("宿主与沙盒协议版本、内存布局及能力集完全一致"));
            CompatibilityLevel::FullCompatible
        };

        let mut fp = FNV1A_64_OFFSET_BASIS;
        fp = fnv1a_u16(fp, host.version.major);
        fp = fnv1a_u16(fp, host.version.minor);
        fp = fnv1a_u16(fp, host.version.patch);
        fp = fnv1a_u16(fp, sandbox.version.major);
        fp = fnv1a_u16(fp, sandbox.version.minor);
        fp = fnv1a_u16(fp, sandbox.version.patch);
        fp = fnv1a_u16(fp, host.layout_revision);
        fp = fnv1a_u16(fp, sandbox.layout_revision);
        fp = fnv1a_u8(fp, host.pointer_width_bits);
        fp = fnv1a_u8(fp, sandbox.pointer_width_bits);
        fp = fnv1a_u8(
            fp,
            match level {
                CompatibilityLevel::FullCompatible => 1,
                CompatibilityLevel::BackwardCompatibleDegraded => 2,
                CompatibilityLevel::Incompatible => 3,
            },
        );
        for cap in &negotiated_capabilities {
            fp = fnv1a_u8(fp, cap.code_id());
        }
        for cap in &missing_required {
            fp = fnv1a_u8(fp, cap.code_id().saturating_add(100));
        }

        CompatibilityAuditReport {
            level,
            negotiated_version,
            negotiated_capabilities,
            missing_required_capabilities: missing_required,
            downgraded_optional_capabilities: downgraded_optional,
            findings,
            audit_fingerprint_fnv64: fp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioSampleFormat {
    F32Planar,
    F64Planar,
}

impl AudioSampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::F32Planar => 4,
            Self::F64Planar => 8,
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::F32Planar => 1,
            Self::F64Planar => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShmRingConfig {
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub sample_format: AudioSampleFormat,
    pub slot_count: usize,
    pub alignment_bytes: usize,
    pub control_header_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShmRegionOffset {
    pub offset_bytes: usize,
    pub size_bytes: usize,
    pub stride_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmDuplexLayout {
    pub config: ShmRingConfig,
    pub magic_tag: u64,
    pub header_region: ShmRegionOffset,
    pub host_to_sandbox_ring: ShmRegionOffset,
    pub sandbox_to_host_ring: ShmRegionOffset,
    pub heartbeat_region: ShmRegionOffset,
    pub slot_header_bytes: usize,
    pub input_slot_payload_bytes: usize,
    pub output_slot_payload_bytes: usize,
    pub slot_mask: usize,
    pub total_shm_bytes: usize,
    pub layout_checksum_fnv64: u64,
}

impl ShmDuplexLayout {
    pub fn compute(config: ShmRingConfig) -> Result<Self, ShmIpcError> {
        if config.sample_rate_hz < MIN_SAMPLE_RATE_HZ || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("sample_rate_hz"),
                reason: format!(
                    "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                    config.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        if config.block_frames < MIN_BLOCK_FRAMES || config.block_frames > MAX_BLOCK_FRAMES {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("block_frames"),
                reason: format!(
                    "音频块帧数 {} 超出允许范围（{}..={}）",
                    config.block_frames, MIN_BLOCK_FRAMES, MAX_BLOCK_FRAMES
                ),
            });
        }
        if config.input_channels == 0 || config.input_channels > MAX_CHANNELS {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("input_channels"),
                reason: format!(
                    "输入声道数 {} 非法（须在 1..={} 之间）",
                    config.input_channels, MAX_CHANNELS
                ),
            });
        }
        if config.output_channels == 0 || config.output_channels > MAX_CHANNELS {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("output_channels"),
                reason: format!(
                    "输出声道数 {} 非法（须在 1..={} 之间）",
                    config.output_channels, MAX_CHANNELS
                ),
            });
        }
        if config.slot_count < MIN_SLOT_COUNT
            || config.slot_count > MAX_SLOT_COUNT
            || !config.slot_count.is_power_of_two()
        {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("slot_count"),
                reason: format!(
                    "环形槽位数 {} 必须为 {}..={} 范围内的 2 的幂",
                    config.slot_count, MIN_SLOT_COUNT, MAX_SLOT_COUNT
                ),
            });
        }
        if config.alignment_bytes < MIN_CACHE_LINE_BYTES
            || !config.alignment_bytes.is_power_of_two()
        {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("alignment_bytes"),
                reason: format!(
                    "内存对齐字节数 {} 必须为不小于 {} 的 2 的幂",
                    config.alignment_bytes, MIN_CACHE_LINE_BYTES
                ),
            });
        }
        if config.control_header_bytes < MIN_CACHE_LINE_BYTES {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("control_header_bytes"),
                reason: format!(
                    "控制头字节数 {} 小于最小缓存行要求 {}",
                    config.control_header_bytes, MIN_CACHE_LINE_BYTES
                ),
            });
        }

        let align = config.alignment_bytes;
        let header_size = align_up(config.control_header_bytes, align)?;
        let slot_header_bytes = align_up(MIN_CACHE_LINE_BYTES, align)?;
        let sample_bytes = config.sample_format.bytes_per_sample();

        let frames_usize = config.block_frames as usize;
        let in_ch_usize = config.input_channels as usize;
        let out_ch_usize = config.output_channels as usize;

        let input_slot_payload_bytes = frames_usize
            .checked_mul(in_ch_usize)
            .and_then(|v| v.checked_mul(sample_bytes))
            .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                field: String::from("input_slot_payload_bytes"),
                reason: String::from("上行音频块负载字节数计算溢出"),
            })?;
        let output_slot_payload_bytes = frames_usize
            .checked_mul(out_ch_usize)
            .and_then(|v| v.checked_mul(sample_bytes))
            .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                field: String::from("output_slot_payload_bytes"),
                reason: String::from("下行音频块负载字节数计算溢出"),
            })?;

        let h2s_stride = align_up(
            slot_header_bytes
                .checked_add(input_slot_payload_bytes)
                .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                    field: String::from("host_to_sandbox_stride"),
                    reason: String::from("上行槽位步长计算溢出"),
                })?,
            align,
        )?;
        let s2h_stride = align_up(
            slot_header_bytes
                .checked_add(output_slot_payload_bytes)
                .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                    field: String::from("sandbox_to_host_stride"),
                    reason: String::from("下行槽位步长计算溢出"),
                })?,
            align,
        )?;

        let h2s_total = h2s_stride.checked_mul(config.slot_count).ok_or_else(|| {
            ShmIpcError::InvalidLayoutParam {
                field: String::from("host_to_sandbox_ring"),
                reason: String::from("上行环形区总字节数计算溢出"),
            }
        })?;
        let s2h_total = s2h_stride.checked_mul(config.slot_count).ok_or_else(|| {
            ShmIpcError::InvalidLayoutParam {
                field: String::from("sandbox_to_host_ring"),
                reason: String::from("下行环形区总字节数计算溢出"),
            }
        })?;

        let heartbeat_size = align_up(HEARTBEAT_REGION_MIN_BYTES, align)?;

        let h2s_offset = header_size;
        let s2h_offset =
            h2s_offset
                .checked_add(h2s_total)
                .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                    field: String::from("sandbox_to_host_offset"),
                    reason: String::from("下行环形区偏移计算溢出"),
                })?;
        let heartbeat_offset =
            s2h_offset
                .checked_add(s2h_total)
                .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                    field: String::from("heartbeat_offset"),
                    reason: String::from("心跳区偏移计算溢出"),
                })?;
        let total_shm_bytes = heartbeat_offset
            .checked_add(heartbeat_size)
            .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
                field: String::from("total_shm_bytes"),
                reason: String::from("共享内存总长度计算溢出"),
            })?;

        let mut checksum = FNV1A_64_OFFSET_BASIS;
        checksum = fnv1a_u64(checksum, SHM_MAGIC_TAG);
        checksum = fnv1a_u32(checksum, config.sample_rate_hz);
        checksum = fnv1a_u32(checksum, config.block_frames);
        checksum = fnv1a_u16(checksum, config.input_channels);
        checksum = fnv1a_u16(checksum, config.output_channels);
        checksum = fnv1a_u8(checksum, config.sample_format.code_id());
        checksum = fnv1a_u64(checksum, config.slot_count as u64);
        checksum = fnv1a_u64(checksum, align as u64);
        checksum = fnv1a_u64(checksum, total_shm_bytes as u64);

        Ok(Self {
            config,
            magic_tag: SHM_MAGIC_TAG,
            header_region: ShmRegionOffset {
                offset_bytes: 0,
                size_bytes: header_size,
                stride_bytes: header_size,
            },
            host_to_sandbox_ring: ShmRegionOffset {
                offset_bytes: h2s_offset,
                size_bytes: h2s_total,
                stride_bytes: h2s_stride,
            },
            sandbox_to_host_ring: ShmRegionOffset {
                offset_bytes: s2h_offset,
                size_bytes: s2h_total,
                stride_bytes: s2h_stride,
            },
            heartbeat_region: ShmRegionOffset {
                offset_bytes: heartbeat_offset,
                size_bytes: heartbeat_size,
                stride_bytes: heartbeat_size,
            },
            slot_header_bytes,
            input_slot_payload_bytes,
            output_slot_payload_bytes,
            slot_mask: config.slot_count - 1,
            total_shm_bytes,
            layout_checksum_fnv64: checksum,
        })
    }

    pub fn block_period_us(&self) -> u64 {
        let numerator = (self.config.block_frames as u128).saturating_mul(1_000_000u128);
        let period = numerator / (self.config.sample_rate_hz as u128);
        if period == 0 { 1 } else { period as u64 }
    }

    pub fn slot_index_for_seq(&self, frame_seq: u64) -> usize {
        (frame_seq as usize) & self.slot_mask
    }

    pub fn slot_offset_host_to_sandbox(&self, slot_index: usize) -> Result<usize, ShmIpcError> {
        if slot_index >= self.config.slot_count {
            return Err(ShmIpcError::SlotIndexOutOfBounds {
                slot_index,
                slot_count: self.config.slot_count,
            });
        }
        Ok(self.host_to_sandbox_ring.offset_bytes
            + slot_index * self.host_to_sandbox_ring.stride_bytes)
    }

    pub fn slot_offset_sandbox_to_host(&self, slot_index: usize) -> Result<usize, ShmIpcError> {
        if slot_index >= self.config.slot_count {
            return Err(ShmIpcError::SlotIndexOutOfBounds {
                slot_index,
                slot_count: self.config.slot_count,
            });
        }
        Ok(self.sandbox_to_host_ring.offset_bytes
            + slot_index * self.sandbox_to_host_ring.stride_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeRequest {
    pub plugin_id: String,
    pub epoch: u64,
    pub magic_tag: u64,
    pub layout_checksum_fnv64: u64,
    pub total_shm_bytes: usize,
    pub host_protocol: ProtocolDescriptor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeResponse {
    pub plugin_id: String,
    pub sandbox_pid: u32,
    pub epoch: u64,
    pub magic_tag: u64,
    pub layout_checksum_fnv64: u64,
    pub mapped_shm_bytes: usize,
    pub sandbox_protocol: ProtocolDescriptor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeReceipt {
    pub plugin_id: String,
    pub sandbox_pid: u32,
    pub epoch: u64,
    pub audit_report: CompatibilityAuditReport,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotState {
    Free,
    InFlightToSandbox,
    ReadyForHost,
    TimedOutAbandoned,
}

impl SlotState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "空闲可写",
            Self::InFlightToSandbox => "已投递待沙盒处理",
            Self::ReadyForHost => "沙盒处理完成待回收",
            Self::TimedOutAbandoned => "超时弃用待重置",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameFlags {
    pub silent_input: bool,
    pub flush_tail: bool,
    pub param_delta_attached: bool,
    pub piggyback_heartbeat: bool,
}

impl FrameFlags {
    pub fn normal() -> Self {
        Self {
            silent_input: false,
            flush_tail: false,
            param_delta_attached: false,
            piggyback_heartbeat: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlockFrameHeader {
    pub epoch: u64,
    pub frame_seq: u64,
    pub slot_index: usize,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub submit_timestamp_us: u64,
    pub hard_deadline_us: u64,
    pub flags: FrameFlags,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameCompletionReport {
    pub epoch: u64,
    pub frame_seq: u64,
    pub slot_index: usize,
    pub complete_timestamp_us: u64,
    pub sandbox_dsp_us: u64,
    pub output_silent: bool,
    pub reported_latency_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeadlineBudgetConfig {
    pub soft_warning_permille: u16,
    pub hard_limit_permille: u16,
    pub ipc_overhead_reserve_us: u64,
    pub jitter_guard_us: u64,
    pub telemetry_window_size: usize,
}

impl DeadlineBudgetConfig {
    pub fn validate(&self, block_period_us: u64) -> Result<(), ShmIpcError> {
        if self.soft_warning_permille == 0 || self.soft_warning_permille > 1000 {
            return Err(ShmIpcError::InvalidBudgetConfig {
                detail: format!(
                    "软警戒千分比 {} 非法（须在 1..=1000 之间）",
                    self.soft_warning_permille
                ),
            });
        }
        if self.hard_limit_permille == 0 || self.hard_limit_permille > 1000 {
            return Err(ShmIpcError::InvalidBudgetConfig {
                detail: format!(
                    "硬截止千分比 {} 非法（须在 1..=1000 之间）",
                    self.hard_limit_permille
                ),
            });
        }
        if self.soft_warning_permille >= self.hard_limit_permille {
            return Err(ShmIpcError::InvalidBudgetConfig {
                detail: format!(
                    "软警戒千分比（{}）必须严格小于硬截止千分比（{}）",
                    self.soft_warning_permille, self.hard_limit_permille
                ),
            });
        }
        if self.telemetry_window_size == 0 || self.telemetry_window_size > 4096 {
            return Err(ShmIpcError::InvalidBudgetConfig {
                detail: format!(
                    "遥测滑动窗口大小 {} 非法（须在 1..=4096 之间）",
                    self.telemetry_window_size
                ),
            });
        }
        let reserved = self
            .ipc_overhead_reserve_us
            .saturating_add(self.jitter_guard_us);
        let hard_raw = block_period_us.saturating_mul(self.hard_limit_permille as u64) / 1000;
        if reserved >= hard_raw {
            return Err(ShmIpcError::InvalidBudgetConfig {
                detail: format!(
                    "IPC 预留与抖动余量之和（{reserved} 微秒）超出硬截止预算上限（{hard_raw} 微秒）"
                ),
            });
        }
        Ok(())
    }

    pub fn effective_thresholds_us(&self, block_period_us: u64) -> (u64, u64) {
        let reserved = self
            .ipc_overhead_reserve_us
            .saturating_add(self.jitter_guard_us);
        let hard_raw = block_period_us.saturating_mul(self.hard_limit_permille as u64) / 1000;
        let soft_raw = block_period_us.saturating_mul(self.soft_warning_permille as u64) / 1000;
        let hard_us = hard_raw.saturating_sub(reserved).max(1);
        let soft_us = soft_raw.saturating_sub(reserved).min(hard_us).max(1);
        (soft_us, hard_us)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeadlineVerdict {
    WithinBudget,
    SoftWarning,
    HardExceeded,
}

impl DeadlineVerdict {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WithinBudget => "预算内正常",
            Self::SoftWarning => "触及软警戒水位",
            Self::HardExceeded => "超出硬截止时间预算",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameAuditOutcome {
    pub frame_seq: u64,
    pub elapsed_us: u64,
    pub block_period_us: u64,
    pub soft_threshold_us: u64,
    pub hard_threshold_us: u64,
    pub load_permille: u16,
    pub verdict: DeadlineVerdict,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlineTelemetrySnapshot {
    pub total_frames: u64,
    pub soft_warning_frames: u64,
    pub hard_exceeded_frames: u64,
    pub window_samples: usize,
    pub avg_elapsed_us: u64,
    pub p95_elapsed_us: u64,
    pub peak_elapsed_us: u64,
    pub overrun_rate_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxHealthFlag {
    Healthy,
    HighLoad,
    Draining,
    Faulted,
}

impl SandboxHealthFlag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康运行",
            Self::HighLoad => "高负载预警",
            Self::Draining => "排空准备重启",
            Self::Faulted => "内部故障崩溃",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogHeartbeatFrame {
    pub epoch: u64,
    pub heartbeat_seq: u64,
    pub timestamp_us: u64,
    pub last_completed_frame_seq: u64,
    pub health: SandboxHealthFlag,
    pub cpu_load_permille: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackPolicy {
    SilentMute,
    DryBypassPassthrough,
}

impl FallbackPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SilentMute => "保护性静音输出",
            Self::DryBypassPassthrough => "干声直通旁路",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackAudioMode {
    ActiveSandbox,
    SilentMute,
    DryBypassPassthrough,
    QuarantinedSilent,
    QuarantinedBypass,
}

impl FallbackAudioMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ActiveSandbox => "沙盒在线处理",
            Self::SilentMute => "失联降级：静音保护",
            Self::DryBypassPassthrough => "失联降级：干声直通",
            Self::QuarantinedSilent => "隔离熔断：持续静音",
            Self::QuarantinedBypass => "隔离熔断：持续直通",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SandboxLifecycleState {
    Uninitialized,
    Handshaking,
    Running,
    DegradedFallback,
    RestartBackoffWait,
    RebuildingShm,
    Quarantined,
}

impl SandboxLifecycleState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Uninitialized => "未初始化",
            Self::Handshaking => "协议握手中",
            Self::Running => "实时运行中",
            Self::DegradedFallback => "失联降级直通/静音",
            Self::RestartBackoffWait => "隔离重启退避等待",
            Self::RebuildingShm => "重建共享内存映射",
            Self::Quarantined => "彻底隔离熔断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultTriggerReason {
    HeartbeatTimeout,
    ConsecutiveDeadlineOverrun,
    SandboxCrashReported,
    ProtocolDesync,
    HandshakeFailure,
}

impl FaultTriggerReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HeartbeatTimeout => "看门狗心跳连续超时失联",
            Self::ConsecutiveDeadlineOverrun => "实时音频块连续超出硬截止预算",
            Self::SandboxCrashReported => "沙盒进程上报内部故障或崩溃退出",
            Self::ProtocolDesync => "音频帧序号或纪元失步",
            Self::HandshakeFailure => "沙盒协议握手失败",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchdogBackoffConfig {
    pub heartbeat_interval_us: u64,
    pub max_missed_heartbeats: u32,
    pub consecutive_deadline_limit: u32,
    pub fallback_policy: FallbackPolicy,
    pub crossfade_ramp_samples: u32,
    pub base_backoff_ms: u64,
    pub backoff_multiplier: u32,
    pub max_backoff_ms: u64,
    pub max_restarts_in_window: u32,
    pub restart_window_ms: u64,
    pub stable_frames_to_recover: u32,
    pub stable_frames_to_reset_backoff: u32,
}

impl WatchdogBackoffConfig {
    pub fn validate(&self) -> Result<(), ShmIpcError> {
        if self.heartbeat_interval_us == 0 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("看门狗心跳周期不能为零"),
            });
        }
        if self.max_missed_heartbeats == 0 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("最大允许连续丢失心跳次数不能为零"),
            });
        }
        if self.consecutive_deadline_limit == 0 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("连续超时熔断阈值不能为零"),
            });
        }
        if self.base_backoff_ms == 0 || self.max_backoff_ms < self.base_backoff_ms {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("退避基础时长必须大于零且不大于最大退避时长"),
            });
        }
        if self.backoff_multiplier < 2 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("指数退避倍率不得小于 2"),
            });
        }
        if self.max_restarts_in_window == 0 || self.restart_window_ms == 0 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("重启风暴统计窗口与最大重启次数必须大于零"),
            });
        }
        if self.stable_frames_to_recover == 0 || self.stable_frames_to_reset_backoff == 0 {
            return Err(ShmIpcError::InvalidWatchdogConfig {
                detail: String::from("恢复稳定帧数与退避重置稳定帧数必须大于零"),
            });
        }
        Ok(())
    }

    pub fn heartbeat_timeout_us(&self) -> u64 {
        self.heartbeat_interval_us
            .saturating_mul(self.max_missed_heartbeats as u64)
    }

    pub fn compute_backoff_ms(&self, attempt_level: u32) -> u64 {
        let mut delay = self.base_backoff_ms;
        let mult = self.backoff_multiplier as u64;
        for _ in 0..attempt_level {
            delay = delay.saturating_mul(mult).min(self.max_backoff_ms);
        }
        delay.min(self.max_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBlockRoutingDecision {
    pub mode: FallbackAudioMode,
    pub ramp_samples: u32,
    pub use_sandbox_output: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SlotRecord {
    state: SlotState,
    last_frame_seq: Option<u64>,
    submit_timestamp_us: u64,
    hard_deadline_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionStatusSnapshot {
    pub plugin_id: String,
    pub lifecycle_state: SandboxLifecycleState,
    pub fallback_mode: FallbackAudioMode,
    pub active_epoch: u64,
    pub next_frame_seq: u64,
    pub last_completed_frame_seq: u64,
    pub last_heartbeat_seq: u64,
    pub last_heartbeat_timestamp_us: u64,
    pub consecutive_overruns: u32,
    pub backoff_level: u32,
    pub next_restart_allowed_us: Option<u64>,
    pub restarts_in_current_window: usize,
    pub reported_latency_samples: u32,
    pub telemetry: DeadlineTelemetrySnapshot,
    pub counters: BTreeMap<String, u64>,
}

pub struct SandboxIpcSession {
    plugin_id: String,
    layout: ShmDuplexLayout,
    host_protocol: ProtocolDescriptor,
    budget_config: DeadlineBudgetConfig,
    watchdog_config: WatchdogBackoffConfig,
    lifecycle_state: SandboxLifecycleState,
    fallback_mode: FallbackAudioMode,
    active_epoch: u64,
    sandbox_pid: Option<u32>,
    negotiated_audit: Option<CompatibilityAuditReport>,
    slots: BTreeMap<usize, SlotRecord>,
    next_submit_seq: u64,
    last_completed_seq: u64,
    last_heartbeat_seq: u64,
    last_heartbeat_timestamp_us: u64,
    consecutive_overruns: u32,
    stable_frames_since_recovery: u32,
    pending_recovery_frames: u32,
    backoff_level: u32,
    next_restart_allowed_us: Option<u64>,
    restart_history_us: VecDeque<u64>,
    reported_latency_samples: u32,
    total_frames: u64,
    soft_warning_frames: u64,
    hard_exceeded_frames: u64,
    window_elapsed_us: VecDeque<u64>,
    window_overrun_flags: VecDeque<bool>,
    counters: BTreeMap<String, u64>,
    diagnostics: VecDeque<DiagnosticEntry>,
}

impl SandboxIpcSession {
    pub fn new(
        plugin_id: impl Into<String>,
        shm_config: ShmRingConfig,
        host_protocol: ProtocolDescriptor,
        budget_config: DeadlineBudgetConfig,
        watchdog_config: WatchdogBackoffConfig,
    ) -> Result<Self, ShmIpcError> {
        let plugin_id = plugin_id.into();
        if plugin_id.trim().is_empty() {
            return Err(ShmIpcError::InvalidLayoutParam {
                field: String::from("plugin_id"),
                reason: String::from("插件标识不能为空"),
            });
        }
        let layout = ShmDuplexLayout::compute(shm_config)?;
        budget_config.validate(layout.block_period_us())?;
        watchdog_config.validate()?;

        let mut slots = BTreeMap::new();
        for idx in 0..layout.config.slot_count {
            slots.insert(
                idx,
                SlotRecord {
                    state: SlotState::Free,
                    last_frame_seq: None,
                    submit_timestamp_us: 0,
                    hard_deadline_us: 0,
                },
            );
        }

        let mut counters = BTreeMap::new();
        counters.insert(String::from("handshake_success"), 0);
        counters.insert(String::from("handshake_failure"), 0);
        counters.insert(String::from("frames_submitted"), 0);
        counters.insert(String::from("frames_completed"), 0);
        counters.insert(String::from("deadline_soft_warnings"), 0);
        counters.insert(String::from("deadline_hard_exceeded"), 0);
        counters.insert(String::from("heartbeats_received"), 0);
        counters.insert(String::from("fault_triggers"), 0);
        counters.insert(String::from("restarts_scheduled"), 0);
        counters.insert(String::from("quarantine_entries"), 0);

        let initial_mode = fallback_mode_for_policy(watchdog_config.fallback_policy, false);

        Ok(Self {
            plugin_id,
            layout,
            host_protocol,
            budget_config,
            watchdog_config,
            lifecycle_state: SandboxLifecycleState::Uninitialized,
            fallback_mode: initial_mode,
            active_epoch: 0,
            sandbox_pid: None,
            negotiated_audit: None,
            slots,
            next_submit_seq: 1,
            last_completed_seq: 0,
            last_heartbeat_seq: 0,
            last_heartbeat_timestamp_us: 0,
            consecutive_overruns: 0,
            stable_frames_since_recovery: 0,
            pending_recovery_frames: 0,
            backoff_level: 0,
            next_restart_allowed_us: None,
            restart_history_us: VecDeque::new(),
            reported_latency_samples: 0,
            total_frames: 0,
            soft_warning_frames: 0,
            hard_exceeded_frames: 0,
            window_elapsed_us: VecDeque::new(),
            window_overrun_flags: VecDeque::new(),
            counters,
            diagnostics: VecDeque::new(),
        })
    }

    pub fn layout(&self) -> &ShmDuplexLayout {
        &self.layout
    }

    pub fn lifecycle_state(&self) -> SandboxLifecycleState {
        self.lifecycle_state
    }

    pub fn fallback_mode(&self) -> FallbackAudioMode {
        self.fallback_mode
    }

    pub fn diagnostics(&self) -> Vec<DiagnosticEntry> {
        self.diagnostics.iter().cloned().collect()
    }

    pub fn begin_handshake(&mut self, now_us: u64) -> Result<HandshakeRequest, ShmIpcError> {
        match self.lifecycle_state {
            SandboxLifecycleState::Uninitialized | SandboxLifecycleState::RebuildingShm => {}
            other => {
                return Err(ShmIpcError::InvalidStateTransition {
                    from: other,
                    action: String::from("发起协议握手"),
                });
            }
        }

        self.active_epoch = self.active_epoch.saturating_add(1);
        self.lifecycle_state = SandboxLifecycleState::Handshaking;
        self.reset_all_slots();
        self.next_submit_seq = 1;
        self.last_completed_seq = 0;
        self.last_heartbeat_seq = 0;
        self.last_heartbeat_timestamp_us = now_us;
        self.consecutive_overruns = 0;
        self.pending_recovery_frames = 0;

        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Info,
            "HANDSHAKE_INIT",
            format!(
                "已向插件「{}」发起第 {} 纪元共享内存握手请求（总字节 {}）",
                self.plugin_id, self.active_epoch, self.layout.total_shm_bytes
            ),
        );

        Ok(HandshakeRequest {
            plugin_id: self.plugin_id.clone(),
            epoch: self.active_epoch,
            magic_tag: self.layout.magic_tag,
            layout_checksum_fnv64: self.layout.layout_checksum_fnv64,
            total_shm_bytes: self.layout.total_shm_bytes,
            host_protocol: self.host_protocol.clone(),
        })
    }

    pub fn complete_handshake(
        &mut self,
        response: &HandshakeResponse,
        now_us: u64,
    ) -> Result<HandshakeReceipt, ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::Handshaking {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("完成协议握手"),
            });
        }

        if response.plugin_id != self.plugin_id {
            self.bump_counter("handshake_failure");
            return Err(ShmIpcError::HandshakeRejected {
                detail: format!(
                    "插件标识不匹配：宿主为「{}」，沙盒回报「{}」",
                    self.plugin_id, response.plugin_id
                ),
            });
        }
        if response.epoch != self.active_epoch {
            self.bump_counter("handshake_failure");
            return Err(ShmIpcError::EpochMismatch {
                active_epoch: self.active_epoch,
                received_epoch: response.epoch,
            });
        }
        if response.magic_tag != self.layout.magic_tag {
            self.bump_counter("handshake_failure");
            return Err(ShmIpcError::HandshakeRejected {
                detail: String::from("共享内存魔数校验失败，可能存在内存映射损坏或字节序不匹配"),
            });
        }
        if response.layout_checksum_fnv64 != self.layout.layout_checksum_fnv64
            || response.mapped_shm_bytes != self.layout.total_shm_bytes
        {
            self.bump_counter("handshake_failure");
            return Err(ShmIpcError::HandshakeRejected {
                detail: format!(
                    "共享内存布局指纹或映射尺寸不一致：宿主 {} 字节，沙盒 {} 字节",
                    self.layout.total_shm_bytes, response.mapped_shm_bytes
                ),
            });
        }

        let audit =
            ProtocolCompatibilityAuditor::audit(&self.host_protocol, &response.sandbox_protocol);
        if audit.level == CompatibilityLevel::Incompatible {
            self.bump_counter("handshake_failure");
            self.trigger_fault(FaultTriggerReason::HandshakeFailure, now_us);
            return Err(ShmIpcError::IncompatibleProtocol {
                detail: audit.findings.join("；"),
            });
        }

        self.sandbox_pid = Some(response.sandbox_pid);
        self.negotiated_audit = Some(audit.clone());
        self.last_heartbeat_timestamp_us = now_us;
        self.bump_counter("handshake_success");

        if self.backoff_level == 0 {
            self.lifecycle_state = SandboxLifecycleState::Running;
            self.fallback_mode = FallbackAudioMode::ActiveSandbox;
        } else {
            self.lifecycle_state = SandboxLifecycleState::Running;
            self.fallback_mode =
                fallback_mode_for_policy(self.watchdog_config.fallback_policy, false);
            self.pending_recovery_frames = self.watchdog_config.stable_frames_to_recover;
        }

        let summary = format!(
            "插件「{}」(PID {}) 第 {} 纪元握手成功：{}",
            self.plugin_id,
            response.sandbox_pid,
            self.active_epoch,
            audit.level.label_zh()
        );
        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Info,
            "HANDSHAKE_OK",
            summary.clone(),
        );

        Ok(HandshakeReceipt {
            plugin_id: self.plugin_id.clone(),
            sandbox_pid: response.sandbox_pid,
            epoch: self.active_epoch,
            audit_report: audit,
            summary,
        })
    }

    pub fn submit_audio_block(
        &mut self,
        now_us: u64,
        flags: FrameFlags,
    ) -> Result<AudioBlockFrameHeader, ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::Running {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("向沙盒投递实时音频块"),
            });
        }

        let frame_seq = self.next_submit_seq;
        let slot_index = self.layout.slot_index_for_seq(frame_seq);
        let slot = self
            .slots
            .get_mut(&slot_index)
            .ok_or(ShmIpcError::SlotIndexOutOfBounds {
                slot_index,
                slot_count: self.layout.config.slot_count,
            })?;

        if slot.state != SlotState::Free {
            return Err(ShmIpcError::SlotNotReady {
                slot_index,
                state: slot.state,
            });
        }

        let (_, hard_us) = self
            .budget_config
            .effective_thresholds_us(self.layout.block_period_us());
        let hard_deadline_us = now_us.saturating_add(hard_us);

        slot.state = SlotState::InFlightToSandbox;
        slot.last_frame_seq = Some(frame_seq);
        slot.submit_timestamp_us = now_us;
        slot.hard_deadline_us = hard_deadline_us;

        self.next_submit_seq = self.next_submit_seq.saturating_add(1);
        self.bump_counter("frames_submitted");

        Ok(AudioBlockFrameHeader {
            epoch: self.active_epoch,
            frame_seq,
            slot_index,
            sample_rate_hz: self.layout.config.sample_rate_hz,
            block_frames: self.layout.config.block_frames,
            input_channels: self.layout.config.input_channels,
            output_channels: self.layout.config.output_channels,
            submit_timestamp_us: now_us,
            hard_deadline_us,
            flags,
        })
    }

    pub fn complete_audio_block(
        &mut self,
        report: &FrameCompletionReport,
    ) -> Result<FrameAuditOutcome, ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::Running {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("回收沙盒音频块结果"),
            });
        }
        if report.epoch != self.active_epoch {
            return Err(ShmIpcError::EpochMismatch {
                active_epoch: self.active_epoch,
                received_epoch: report.epoch,
            });
        }

        let target_seq = self.last_completed_seq.saturating_add(1);
        if report.frame_seq != target_seq {
            let detail = if report.frame_seq < target_seq {
                String::from("检测到重复帧或过期乱序帧")
            } else {
                format!(
                    "检测到中间丢失 {} 个音频块帧",
                    report.frame_seq.saturating_sub(target_seq)
                )
            };
            self.trigger_fault(
                FaultTriggerReason::ProtocolDesync,
                report.complete_timestamp_us,
            );
            return Err(ShmIpcError::FrameSequenceViolation {
                target_seq,
                received_seq: report.frame_seq,
                detail,
            });
        }

        let slot_index = self.layout.slot_index_for_seq(report.frame_seq);
        if report.slot_index != slot_index {
            return Err(ShmIpcError::SlotIndexOutOfBounds {
                slot_index: report.slot_index,
                slot_count: self.layout.config.slot_count,
            });
        }

        let (submit_ts, _) = {
            let slot =
                self.slots
                    .get_mut(&slot_index)
                    .ok_or(ShmIpcError::SlotIndexOutOfBounds {
                        slot_index,
                        slot_count: self.layout.config.slot_count,
                    })?;
            if slot.state != SlotState::InFlightToSandbox
                || slot.last_frame_seq != Some(report.frame_seq)
            {
                return Err(ShmIpcError::SlotNotReady {
                    slot_index,
                    state: slot.state,
                });
            }
            let submit_ts = slot.submit_timestamp_us;
            let hard_dl = slot.hard_deadline_us;
            slot.state = SlotState::ReadyForHost;
            slot.state = SlotState::Free;
            (submit_ts, hard_dl)
        };

        let elapsed_us = report.complete_timestamp_us.saturating_sub(submit_ts);
        let block_period_us = self.layout.block_period_us();
        let (soft_us, hard_us) = self.budget_config.effective_thresholds_us(block_period_us);
        let load_permille = ((elapsed_us as u128).saturating_mul(1000u128)
            / (block_period_us as u128))
            .min(u16::MAX as u128) as u16;

        let verdict = if elapsed_us > hard_us {
            DeadlineVerdict::HardExceeded
        } else if elapsed_us > soft_us {
            DeadlineVerdict::SoftWarning
        } else {
            DeadlineVerdict::WithinBudget
        };

        self.last_completed_seq = report.frame_seq;
        self.reported_latency_samples = report.reported_latency_samples;
        self.total_frames = self.total_frames.saturating_add(1);
        self.bump_counter("frames_completed");
        self.record_telemetry_sample(elapsed_us, verdict == DeadlineVerdict::HardExceeded);

        match verdict {
            DeadlineVerdict::WithinBudget => {
                self.consecutive_overruns = 0;
                self.advance_recovery_stability(report.complete_timestamp_us);
            }
            DeadlineVerdict::SoftWarning => {
                self.soft_warning_frames = self.soft_warning_frames.saturating_add(1);
                self.bump_counter("deadline_soft_warnings");
                self.consecutive_overruns = 0;
                self.push_diagnostic(
                    report.complete_timestamp_us,
                    DiagnosticSeverity::Warning,
                    "DEADLINE_SOFT_WARN",
                    format!(
                        "音频帧 #{} 往返耗时 {} 微秒（沙盒 DSP {} 微秒），已触及软警戒阈值 {} 微秒",
                        report.frame_seq, elapsed_us, report.sandbox_dsp_us, soft_us
                    ),
                );
                self.advance_recovery_stability(report.complete_timestamp_us);
            }
            DeadlineVerdict::HardExceeded => {
                self.hard_exceeded_frames = self.hard_exceeded_frames.saturating_add(1);
                self.bump_counter("deadline_hard_exceeded");
                self.consecutive_overruns = self.consecutive_overruns.saturating_add(1);
                self.stable_frames_since_recovery = 0;
                self.push_diagnostic(
                    report.complete_timestamp_us,
                    DiagnosticSeverity::Critical,
                    "DEADLINE_HARD_OVERRUN",
                    format!(
                        "音频帧 #{} 往返耗时 {} 微秒超出硬截止阈值 {} 微秒（连续超时 {}/{}）",
                        report.frame_seq,
                        elapsed_us,
                        hard_us,
                        self.consecutive_overruns,
                        self.watchdog_config.consecutive_deadline_limit
                    ),
                );
                if self.consecutive_overruns >= self.watchdog_config.consecutive_deadline_limit {
                    self.trigger_fault(
                        FaultTriggerReason::ConsecutiveDeadlineOverrun,
                        report.complete_timestamp_us,
                    );
                }
            }
        }

        let summary = format!(
            "音频帧 #{} 审计结论：{}（耗时 {} 微秒 / 周期 {} 微秒，负载 {}‰）",
            report.frame_seq,
            verdict.label_zh(),
            elapsed_us,
            block_period_us,
            load_permille
        );

        Ok(FrameAuditOutcome {
            frame_seq: report.frame_seq,
            elapsed_us,
            block_period_us,
            soft_threshold_us: soft_us,
            hard_threshold_us: hard_us,
            load_permille,
            verdict,
            summary,
        })
    }

    pub fn record_heartbeat(
        &mut self,
        heartbeat: &WatchdogHeartbeatFrame,
    ) -> Result<(), ShmIpcError> {
        if heartbeat.epoch != self.active_epoch {
            return Err(ShmIpcError::EpochMismatch {
                active_epoch: self.active_epoch,
                received_epoch: heartbeat.epoch,
            });
        }
        if heartbeat.heartbeat_seq <= self.last_heartbeat_seq {
            return Err(ShmIpcError::FrameSequenceViolation {
                target_seq: self.last_heartbeat_seq.saturating_add(1),
                received_seq: heartbeat.heartbeat_seq,
                detail: String::from("看门狗心跳序号未单调递增"),
            });
        }

        self.last_heartbeat_seq = heartbeat.heartbeat_seq;
        self.last_heartbeat_timestamp_us = heartbeat.timestamp_us;
        self.bump_counter("heartbeats_received");

        match heartbeat.health {
            SandboxHealthFlag::Healthy => {}
            SandboxHealthFlag::HighLoad => {
                self.push_diagnostic(
                    heartbeat.timestamp_us,
                    DiagnosticSeverity::Warning,
                    "SANDBOX_HIGH_LOAD",
                    format!(
                        "沙盒心跳 #{} 上报高负载预警（CPU 占用 {}‰，已完成帧 #{}）",
                        heartbeat.heartbeat_seq,
                        heartbeat.cpu_load_permille,
                        heartbeat.last_completed_frame_seq
                    ),
                );
            }
            SandboxHealthFlag::Draining => {
                self.push_diagnostic(
                    heartbeat.timestamp_us,
                    DiagnosticSeverity::Info,
                    "SANDBOX_DRAINING",
                    format!(
                        "沙盒心跳 #{} 正在排空尾音准备受控重启",
                        heartbeat.heartbeat_seq
                    ),
                );
            }
            SandboxHealthFlag::Faulted => {
                self.trigger_fault(
                    FaultTriggerReason::SandboxCrashReported,
                    heartbeat.timestamp_us,
                );
            }
        }
        Ok(())
    }

    pub fn evaluate_watchdog(&mut self, now_us: u64) -> AudioBlockRoutingDecision {
        if self.lifecycle_state == SandboxLifecycleState::Running {
            let timeout_us = self.watchdog_config.heartbeat_timeout_us();
            let silent_span_us = now_us.saturating_sub(self.last_heartbeat_timestamp_us);
            if silent_span_us > timeout_us {
                self.abandon_inflight_slots();
                self.trigger_fault(FaultTriggerReason::HeartbeatTimeout, now_us);
            }
        }

        match self.lifecycle_state {
            SandboxLifecycleState::Running => {
                if self.fallback_mode == FallbackAudioMode::ActiveSandbox {
                    AudioBlockRoutingDecision {
                        mode: FallbackAudioMode::ActiveSandbox,
                        ramp_samples: 0,
                        use_sandbox_output: true,
                        reason: String::from("沙盒运行正常且心跳在看门狗窗口内，直出湿声信号"),
                    }
                } else {
                    AudioBlockRoutingDecision {
                        mode: self.fallback_mode,
                        ramp_samples: self.watchdog_config.crossfade_ramp_samples,
                        use_sandbox_output: false,
                        reason: format!(
                            "沙盒已重启握手，正在执行恢复稳定期观测（剩余 {} 帧），暂维持「{}」",
                            self.pending_recovery_frames,
                            self.fallback_mode.label_zh()
                        ),
                    }
                }
            }
            SandboxLifecycleState::DegradedFallback | SandboxLifecycleState::RestartBackoffWait => {
                AudioBlockRoutingDecision {
                    mode: self.fallback_mode,
                    ramp_samples: self.watchdog_config.crossfade_ramp_samples,
                    use_sandbox_output: false,
                    reason: format!(
                        "沙盒失联或退避等待中，音频线程零阻塞切换至「{}」",
                        self.fallback_mode.label_zh()
                    ),
                }
            }
            SandboxLifecycleState::Quarantined => AudioBlockRoutingDecision {
                mode: self.fallback_mode,
                ramp_samples: self.watchdog_config.crossfade_ramp_samples,
                use_sandbox_output: false,
                reason: format!(
                    "沙盒已触发重启风暴隔离熔断，持续保持「{}」直至人工重置",
                    self.fallback_mode.label_zh()
                ),
            },
            SandboxLifecycleState::Uninitialized
            | SandboxLifecycleState::Handshaking
            | SandboxLifecycleState::RebuildingShm => AudioBlockRoutingDecision {
                mode: self.fallback_mode,
                ramp_samples: self.watchdog_config.crossfade_ramp_samples,
                use_sandbox_output: false,
                reason: format!(
                    "沙盒处于「{}」阶段，音频线程暂采用「{}」",
                    self.lifecycle_state.label_zh(),
                    self.fallback_mode.label_zh()
                ),
            },
        }
    }

    pub fn schedule_isolated_restart(&mut self, now_us: u64) -> Result<u64, ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::DegradedFallback {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("排期隔离重启"),
            });
        }

        let window_us = self.watchdog_config.restart_window_ms.saturating_mul(1_000);
        while let Some(&front) = self.restart_history_us.front() {
            if now_us.saturating_sub(front) > window_us {
                self.restart_history_us.pop_front();
            } else {
                break;
            }
        }

        if self.restart_history_us.len() >= self.watchdog_config.max_restarts_in_window as usize {
            self.lifecycle_state = SandboxLifecycleState::Quarantined;
            self.fallback_mode =
                fallback_mode_for_policy(self.watchdog_config.fallback_policy, true);
            self.next_restart_allowed_us = None;
            self.bump_counter("quarantine_entries");
            self.push_diagnostic(
                now_us,
                DiagnosticSeverity::Critical,
                "SANDBOX_QUARANTINED",
                format!(
                    "在 {} 毫秒窗口内已达最大重启次数 {}，插件「{}」转入彻底隔离熔断",
                    self.watchdog_config.restart_window_ms,
                    self.watchdog_config.max_restarts_in_window,
                    self.plugin_id
                ),
            );
            return Err(ShmIpcError::InvalidStateTransition {
                from: SandboxLifecycleState::Quarantined,
                action: String::from("已达重启上限并进入隔离熔断"),
            });
        }

        let backoff_ms = self.watchdog_config.compute_backoff_ms(self.backoff_level);
        let ready_at_us = now_us.saturating_add(backoff_ms.saturating_mul(1_000));
        self.backoff_level = self.backoff_level.saturating_add(1);
        self.restart_history_us.push_back(now_us);
        self.next_restart_allowed_us = Some(ready_at_us);
        self.lifecycle_state = SandboxLifecycleState::RestartBackoffWait;
        self.bump_counter("restarts_scheduled");

        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Warning,
            "RESTART_BACKOFF_SCHEDULED",
            format!(
                "已为插件「{}」排期隔离重启：退避层级 {}，退避等待 {} 毫秒",
                self.plugin_id, self.backoff_level, backoff_ms
            ),
        );

        Ok(ready_at_us)
    }

    pub fn try_begin_shm_rebuild(&mut self, now_us: u64) -> Result<bool, ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::RestartBackoffWait {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("尝试进入共享内存重建"),
            });
        }
        let ready_at = match self.next_restart_allowed_us {
            Some(ts) => ts,
            None => 0,
        };
        if now_us < ready_at {
            return Ok(false);
        }

        self.lifecycle_state = SandboxLifecycleState::RebuildingShm;
        self.next_restart_allowed_us = None;
        self.sandbox_pid = None;
        self.reset_all_slots();
        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Info,
            "SHM_REBUILD_BEGIN",
            format!(
                "退避冷却已结束，开始为插件「{}」重建隔离共享内存",
                self.plugin_id
            ),
        );
        Ok(true)
    }

    pub fn manual_reset_quarantine(&mut self, now_us: u64) -> Result<(), ShmIpcError> {
        if self.lifecycle_state != SandboxLifecycleState::Quarantined {
            return Err(ShmIpcError::InvalidStateTransition {
                from: self.lifecycle_state,
                action: String::from("人工解除隔离熔断"),
            });
        }
        self.lifecycle_state = SandboxLifecycleState::RebuildingShm;
        self.fallback_mode = fallback_mode_for_policy(self.watchdog_config.fallback_policy, false);
        self.backoff_level = 0;
        self.restart_history_us.clear();
        self.next_restart_allowed_us = None;
        self.consecutive_overruns = 0;
        self.reset_all_slots();
        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Info,
            "QUARANTINE_MANUAL_RESET",
            format!(
                "已人工解除插件「{}」的隔离熔断，允许重新建立共享内存会话",
                self.plugin_id
            ),
        );
        Ok(())
    }

    pub fn telemetry_snapshot(&self) -> DeadlineTelemetrySnapshot {
        let window_samples = self.window_elapsed_us.len();
        if window_samples == 0 {
            return DeadlineTelemetrySnapshot {
                total_frames: self.total_frames,
                soft_warning_frames: self.soft_warning_frames,
                hard_exceeded_frames: self.hard_exceeded_frames,
                window_samples: 0,
                avg_elapsed_us: 0,
                p95_elapsed_us: 0,
                peak_elapsed_us: 0,
                overrun_rate_permille: 0,
            };
        }

        let mut sorted: Vec<u64> = self.window_elapsed_us.iter().copied().collect();
        sorted.sort_unstable();
        let sum: u128 = sorted.iter().map(|&v| v as u128).sum();
        let avg_elapsed_us = (sum / (window_samples as u128)) as u64;
        let peak_elapsed_us = sorted[window_samples - 1];
        let p95_idx = ((window_samples.saturating_mul(95)).saturating_add(99) / 100)
            .saturating_sub(1)
            .min(window_samples - 1);
        let p95_elapsed_us = sorted[p95_idx];

        let overrun_count = self
            .window_overrun_flags
            .iter()
            .filter(|&&flag| flag)
            .count();
        let overrun_rate_permille =
            ((overrun_count as u128).saturating_mul(1000u128) / (window_samples as u128)) as u16;

        DeadlineTelemetrySnapshot {
            total_frames: self.total_frames,
            soft_warning_frames: self.soft_warning_frames,
            hard_exceeded_frames: self.hard_exceeded_frames,
            window_samples,
            avg_elapsed_us,
            p95_elapsed_us,
            peak_elapsed_us,
            overrun_rate_permille,
        }
    }

    pub fn status_snapshot(&self) -> SessionStatusSnapshot {
        SessionStatusSnapshot {
            plugin_id: self.plugin_id.clone(),
            lifecycle_state: self.lifecycle_state,
            fallback_mode: self.fallback_mode,
            active_epoch: self.active_epoch,
            next_frame_seq: self.next_submit_seq,
            last_completed_frame_seq: self.last_completed_seq,
            last_heartbeat_seq: self.last_heartbeat_seq,
            last_heartbeat_timestamp_us: self.last_heartbeat_timestamp_us,
            consecutive_overruns: self.consecutive_overruns,
            backoff_level: self.backoff_level,
            next_restart_allowed_us: self.next_restart_allowed_us,
            restarts_in_current_window: self.restart_history_us.len(),
            reported_latency_samples: self.reported_latency_samples,
            telemetry: self.telemetry_snapshot(),
            counters: self.counters.clone(),
        }
    }

    pub fn negotiated_audit(&self) -> Option<&CompatibilityAuditReport> {
        self.negotiated_audit.as_ref()
    }

    fn trigger_fault(&mut self, reason: FaultTriggerReason, now_us: u64) {
        self.bump_counter("fault_triggers");
        self.lifecycle_state = SandboxLifecycleState::DegradedFallback;
        self.fallback_mode = fallback_mode_for_policy(self.watchdog_config.fallback_policy, false);
        self.stable_frames_since_recovery = 0;
        self.pending_recovery_frames = 0;
        self.push_diagnostic(
            now_us,
            DiagnosticSeverity::Critical,
            "SANDBOX_FAULT_DEGRADED",
            format!(
                "插件「{}」触发故障（{}），已无阻塞切入「{}」",
                self.plugin_id,
                reason.label_zh(),
                self.fallback_mode.label_zh()
            ),
        );
    }

    fn advance_recovery_stability(&mut self, now_us: u64) {
        if self.pending_recovery_frames > 0 {
            self.pending_recovery_frames = self.pending_recovery_frames.saturating_sub(1);
            if self.pending_recovery_frames == 0 {
                self.fallback_mode = FallbackAudioMode::ActiveSandbox;
                self.push_diagnostic(
                    now_us,
                    DiagnosticSeverity::Info,
                    "SANDBOX_WET_RESTORED",
                    format!(
                        "插件「{}」已连续稳定通过恢复观测期，按 {} 采样斜坡平滑切回湿声输出",
                        self.plugin_id, self.watchdog_config.crossfade_ramp_samples
                    ),
                );
            }
        }
        if self.backoff_level > 0 {
            self.stable_frames_since_recovery = self.stable_frames_since_recovery.saturating_add(1);
            if self.stable_frames_since_recovery
                >= self.watchdog_config.stable_frames_to_reset_backoff
            {
                self.backoff_level = 0;
                self.stable_frames_since_recovery = 0;
                self.push_diagnostic(
                    now_us,
                    DiagnosticSeverity::Info,
                    "BACKOFF_LEVEL_RESET",
                    format!(
                        "插件「{}」长期稳定运行达标，已自动清零隔离重启退避层级",
                        self.plugin_id
                    ),
                );
            }
        }
    }

    fn record_telemetry_sample(&mut self, elapsed_us: u64, is_hard_overrun: bool) {
        let cap = self.budget_config.telemetry_window_size;
        if self.window_elapsed_us.len() >= cap {
            self.window_elapsed_us.pop_front();
        }
        if self.window_overrun_flags.len() >= cap {
            self.window_overrun_flags.pop_front();
        }
        self.window_elapsed_us.push_back(elapsed_us);
        self.window_overrun_flags.push_back(is_hard_overrun);
    }

    fn reset_all_slots(&mut self) {
        for slot in self.slots.values_mut() {
            slot.state = SlotState::Free;
            slot.last_frame_seq = None;
            slot.submit_timestamp_us = 0;
            slot.hard_deadline_us = 0;
        }
    }

    fn abandon_inflight_slots(&mut self) {
        for slot in self.slots.values_mut() {
            if slot.state == SlotState::InFlightToSandbox {
                slot.state = SlotState::TimedOutAbandoned;
            }
        }
    }

    fn bump_counter(&mut self, key: &str) {
        if let Some(entry) = self.counters.get_mut(key) {
            *entry = entry.saturating_add(1);
        } else {
            self.counters.insert(String::from(key), 1);
        }
    }

    fn push_diagnostic(
        &mut self,
        timestamp_us: u64,
        severity: DiagnosticSeverity,
        code: &str,
        message: String,
    ) {
        if self.diagnostics.len() >= MAX_DIAGNOSTIC_LOG_LEN {
            self.diagnostics.pop_front();
        }
        self.diagnostics.push_back(DiagnosticEntry {
            timestamp_us,
            severity,
            code: String::from(code),
            message,
        });
    }
}

fn fallback_mode_for_policy(policy: FallbackPolicy, quarantined: bool) -> FallbackAudioMode {
    match (policy, quarantined) {
        (FallbackPolicy::SilentMute, false) => FallbackAudioMode::SilentMute,
        (FallbackPolicy::DryBypassPassthrough, false) => FallbackAudioMode::DryBypassPassthrough,
        (FallbackPolicy::SilentMute, true) => FallbackAudioMode::QuarantinedSilent,
        (FallbackPolicy::DryBypassPassthrough, true) => FallbackAudioMode::QuarantinedBypass,
    }
}

fn align_up(value: usize, align: usize) -> Result<usize, ShmIpcError> {
    if align == 0 || !align.is_power_of_two() {
        return Err(ShmIpcError::InvalidLayoutParam {
            field: String::from("alignment_bytes"),
            reason: String::from("对齐值必须为非零的 2 的幂"),
        });
    }
    let mask = align - 1;
    value
        .checked_add(mask)
        .map(|v| v & !mask)
        .ok_or_else(|| ShmIpcError::InvalidLayoutParam {
            field: String::from("alignment_bytes"),
            reason: String::from("内存对齐向上取整发生溢出"),
        })
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= byte as u64;
    hash.wrapping_mul(FNV1A_64_PRIME)
}

fn fnv1a_u16(hash: u64, value: u16) -> u64 {
    let bytes = value.to_le_bytes();
    let h = fnv1a_u8(hash, bytes[0]);
    fnv1a_u8(h, bytes[1])
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    let mut h = hash;
    for b in value.to_le_bytes() {
        h = fnv1a_u8(h, b);
    }
    h
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    let mut h = hash;
    for b in value.to_le_bytes() {
        h = fnv1a_u8(h, b);
    }
    h
}
