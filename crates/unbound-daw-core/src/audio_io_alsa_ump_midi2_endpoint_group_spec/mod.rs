use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn max_group_count() -> u8 {
    16
}

fn max_block_id() -> u8 {
    31
}

fn protocol_bit_midi1() -> u8 {
    0x01
}

fn protocol_bit_midi2() -> u8 {
    0x02
}

fn min_ump_kernel_major() -> u32 {
    6
}

fn min_ump_kernel_minor() -> u32 {
    5
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AlsaUmpSpecError {
    EmptyEndpointId,
    DuplicateEndpointId(String),
    InvalidCardOrDevice {
        field: &'static str,
        value: u32,
    },
    InvalidKernelVersion {
        major: u32,
        minor: u32,
    },
    InvalidGroupRange {
        first_group: u8,
        span: u8,
    },
    InvalidFunctionBlockId {
        endpoint_id: String,
        block_id: u8,
    },
    DuplicateFunctionBlockId {
        endpoint_id: String,
        block_id: u8,
    },
    OverlappingFunctionBlockGroups {
        endpoint_id: String,
        group: u8,
        existing_block_id: u8,
        new_block_id: u8,
    },
    InvalidProtocolBitmask {
        endpoint_id: String,
        protocols: u8,
    },
    InvalidMaxGroups {
        endpoint_id: String,
        max_groups: u8,
    },
    InvalidLegacyPortCount {
        endpoint_id: String,
        count: u8,
    },
    InvalidMidi2PacketWords {
        packet_type: u8,
        word_count: usize,
    },
    InvalidLegacyMidiStatus {
        status: u8,
    },
    LegacyDowngradeForbidden {
        endpoint_id: String,
    },
    EndpointNotFound(String),
    NoUsableGroup {
        endpoint_id: String,
    },
    InvalidLegacyPortIndex {
        endpoint_id: String,
        port_index: u8,
    },
}

impl fmt::Display for AlsaUmpSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEndpointId => write!(f, "端点标识不能为空"),
            Self::DuplicateEndpointId(id) => write!(f, "重复的端点标识：{id}"),
            Self::InvalidCardOrDevice { field, value } => {
                write!(f, "非法的 ALSA 设备字段 {field}：{value}")
            }
            Self::InvalidKernelVersion { major, minor } => {
                write!(f, "非法的内核版本号：{major}.{minor}")
            }
            Self::InvalidGroupRange { first_group, span } => {
                write!(
                    f,
                    "Function Block 组范围越界：起始组={first_group}，跨度={span}，必须位于 0..=15"
                )
            }
            Self::InvalidFunctionBlockId {
                endpoint_id,
                block_id,
            } => write!(
                f,
                "端点 {endpoint_id} 存在非法的 Function Block 编号：{block_id}"
            ),
            Self::DuplicateFunctionBlockId {
                endpoint_id,
                block_id,
            } => write!(
                f,
                "端点 {endpoint_id} 存在重复的 Function Block 编号：{block_id}"
            ),
            Self::OverlappingFunctionBlockGroups {
                endpoint_id,
                group,
                existing_block_id,
                new_block_id,
            } => write!(
                f,
                "端点 {endpoint_id} 的组 {group} 映射重叠：块 {existing_block_id} 与块 {new_block_id} 冲突"
            ),
            Self::InvalidProtocolBitmask {
                endpoint_id,
                protocols,
            } => write!(f, "端点 {endpoint_id} 的协议位掩码无效：0x{protocols:02x}"),
            Self::InvalidMaxGroups {
                endpoint_id,
                max_groups,
            } => write!(
                f,
                "端点 {endpoint_id} 的最大组数非法：{max_groups}，必须位于 1..=16"
            ),
            Self::InvalidLegacyPortCount { endpoint_id, count } => {
                write!(
                    f,
                    "端点 {endpoint_id} 的旧版 MIDI 1.0 端口数量非法：{count}"
                )
            }
            Self::InvalidMidi2PacketWords {
                packet_type,
                word_count,
            } => write!(f, "UMP 报文类型 {packet_type} 与字长度 {word_count} 不匹配"),
            Self::InvalidLegacyMidiStatus { status } => {
                write!(f, "非法的旧版 MIDI 1.0 通道语音状态字节：0x{status:02x}")
            }
            Self::LegacyDowngradeForbidden { endpoint_id } => {
                write!(
                    f,
                    "当前策略禁止端点 {endpoint_id} 从 MIDI 2.0 降级为旧版 MIDI 1.0"
                )
            }
            Self::EndpointNotFound(id) => write!(f, "未找到指定端点：{id}"),
            Self::NoUsableGroup { endpoint_id } => {
                write!(f, "端点 {endpoint_id} 不存在可用的激活组")
            }
            Self::InvalidLegacyPortIndex {
                endpoint_id,
                port_index,
            } => write!(f, "端点 {endpoint_id} 的旧版端口索引越界：{port_index}"),
        }
    }
}

impl Error for AlsaUmpSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AlsaKernelVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl AlsaKernelVersion {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    pub fn supports_alsa_ump_rawmidi(&self) -> bool {
        (self.major, self.minor) >= (min_ump_kernel_major(), min_ump_kernel_minor())
    }

    pub fn supports_ump_function_blocks(&self) -> bool {
        self.supports_alsa_ump_rawmidi()
    }

    pub fn supports_ump_endpoint_info(&self) -> bool {
        self.supports_alsa_ump_rawmidi()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmpProtocolVersion {
    Midi1Legacy,
    Midi1Ump,
    Midi2Ump,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmpDirection {
    Input,
    Output,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmpUiHint {
    Unknown,
    Receiver,
    Sender,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmpMidi1CompatMode {
    NotMidi1,
    Midi1UpTo32Mbps,
    Midi1UpTo64Mbps,
    Midi1LegacyRaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    PreferMidi2AllowFallback,
    RequireMidi2Strict,
    ForceLegacyMidi1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyFallbackReason {
    KernelTooOld,
    EndpointNoMidi2Bit,
    NoActiveFunctionBlocks,
    ForcedByPolicy,
    EndpointMissingUmpNode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AlsaDeviceAddress {
    pub card: u32,
    pub device: u32,
    pub subdevice: u32,
}

impl AlsaDeviceAddress {
    pub fn new(card: u32, device: u32, subdevice: u32) -> Self {
        Self {
            card,
            device,
            subdevice,
        }
    }

    pub fn ump_device_path(&self) -> String {
        format!("/dev/snd/umpC{}D{}", self.card, self.device)
    }

    pub fn legacy_rawmidi_path(&self) -> String {
        format!("/dev/snd/midiC{}D{}", self.card, self.device)
    }

    pub fn seq_client_key(&self) -> String {
        format!("hw:{},{},{}", self.card, self.device, self.subdevice)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UmpEndpointInfo {
    pub endpoint_id: String,
    pub name: String,
    pub product_instance_id: String,
    pub address: AlsaDeviceAddress,
    pub protocol_mask: u8,
    pub static_function_blocks: bool,
    pub ump_version_major: u8,
    pub ump_version_minor: u8,
    pub legacy_port_count: u8,
    pub max_groups: u8,
    pub supports_jr_timestamps: bool,
}

impl UmpEndpointInfo {
    pub fn supports_midi1_protocol(&self) -> bool {
        (self.protocol_mask & protocol_bit_midi1()) != 0
    }

    pub fn supports_midi2_protocol(&self) -> bool {
        (self.protocol_mask & protocol_bit_midi2()) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionBlockDescriptor {
    pub block_id: u8,
    pub name: String,
    pub active: bool,
    pub direction: UmpDirection,
    pub ui_hint: UmpUiHint,
    pub midi1_compat: UmpMidi1CompatMode,
    pub first_group: u8,
    pub group_span: u8,
    pub midi_ci_version: u8,
    pub max_sysex8_streams: u8,
}

impl FunctionBlockDescriptor {
    pub fn group_range(&self) -> Result<(u8, u8), AlsaUmpSpecError> {
        if self.group_span == 0 {
            return Err(AlsaUmpSpecError::InvalidGroupRange {
                first_group: self.first_group,
                span: self.group_span,
            });
        }
        let end = self.first_group.saturating_add(self.group_span);
        if self.first_group >= max_group_count() || end > max_group_count() {
            return Err(AlsaUmpSpecError::InvalidGroupRange {
                first_group: self.first_group,
                span: self.group_span,
            });
        }
        Ok((self.first_group, end))
    }

    pub fn is_midi1_only(&self) -> bool {
        matches!(
            self.midi1_compat,
            UmpMidi1CompatMode::Midi1UpTo32Mbps
                | UmpMidi1CompatMode::Midi1UpTo64Mbps
                | UmpMidi1CompatMode::Midi1LegacyRaw
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UmpGroupMapping {
    pub group: u8,
    pub block_id: u8,
    pub block_name: String,
    pub direction: UmpDirection,
    pub active: bool,
    pub protocol: UmpProtocolVersion,
    pub midi1_compat: UmpMidi1CompatMode,
    pub legacy_port_index: Option<u8>,
    pub daw_port_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointDiscoveryReport {
    pub endpoint_id: String,
    pub selected_protocol: UmpProtocolVersion,
    pub device_path: String,
    pub used_fallback: bool,
    pub fallback_reason: Option<LegacyFallbackReason>,
    pub group_mappings: BTreeMap<u8, UmpGroupMapping>,
    pub legacy_port_to_group: BTreeMap<u8, u8>,
    pub active_group_count: usize,
    pub inactive_groups: BTreeSet<u8>,
    pub jr_timestamps_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoverySummary {
    pub total_endpoints: usize,
    pub midi2_native_endpoints: usize,
    pub midi1_ump_endpoints: usize,
    pub legacy_fallback_endpoints: usize,
    pub total_active_groups: usize,
    pub reports: BTreeMap<String, EndpointDiscoveryReport>,
}

pub fn validate_kernel_version(version: AlsaKernelVersion) -> Result<(), AlsaUmpSpecError> {
    if version.major == 0 || version.major > 99 || version.minor > 999 {
        return Err(AlsaUmpSpecError::InvalidKernelVersion {
            major: version.major,
            minor: version.minor,
        });
    }
    Ok(())
}

pub fn validate_endpoint_info(info: &UmpEndpointInfo) -> Result<(), AlsaUmpSpecError> {
    if info.endpoint_id.trim().is_empty() {
        return Err(AlsaUmpSpecError::EmptyEndpointId);
    }
    if info.address.card > 255 {
        return Err(AlsaUmpSpecError::InvalidCardOrDevice {
            field: "card",
            value: info.address.card,
        });
    }
    if info.address.device > 255 {
        return Err(AlsaUmpSpecError::InvalidCardOrDevice {
            field: "device",
            value: info.address.device,
        });
    }
    if info.address.subdevice > 255 {
        return Err(AlsaUmpSpecError::InvalidCardOrDevice {
            field: "subdevice",
            value: info.address.subdevice,
        });
    }
    let allowed = protocol_bit_midi1() | protocol_bit_midi2();
    if info.protocol_mask == 0 || (info.protocol_mask & !allowed) != 0 {
        return Err(AlsaUmpSpecError::InvalidProtocolBitmask {
            endpoint_id: info.endpoint_id.clone(),
            protocols: info.protocol_mask,
        });
    }
    if info.max_groups == 0 || info.max_groups > max_group_count() {
        return Err(AlsaUmpSpecError::InvalidMaxGroups {
            endpoint_id: info.endpoint_id.clone(),
            max_groups: info.max_groups,
        });
    }
    if info.legacy_port_count > max_group_count() {
        return Err(AlsaUmpSpecError::InvalidLegacyPortCount {
            endpoint_id: info.endpoint_id.clone(),
            count: info.legacy_port_count,
        });
    }
    Ok(())
}

pub fn validate_function_blocks(
    endpoint_id: &str,
    blocks: &[FunctionBlockDescriptor],
) -> Result<BTreeMap<u8, FunctionBlockDescriptor>, AlsaUmpSpecError> {
    let mut by_id = BTreeMap::new();
    let mut group_owner: BTreeMap<u8, u8> = BTreeMap::new();
    for block in blocks {
        if block.block_id > max_block_id() {
            return Err(AlsaUmpSpecError::InvalidFunctionBlockId {
                endpoint_id: endpoint_id.to_string(),
                block_id: block.block_id,
            });
        }
        if by_id.contains_key(&block.block_id) {
            return Err(AlsaUmpSpecError::DuplicateFunctionBlockId {
                endpoint_id: endpoint_id.to_string(),
                block_id: block.block_id,
            });
        }
        let (start, end) = block.group_range()?;
        for group in start..end {
            if let Some(existing_block_id) = group_owner.get(&group).copied() {
                return Err(AlsaUmpSpecError::OverlappingFunctionBlockGroups {
                    endpoint_id: endpoint_id.to_string(),
                    group,
                    existing_block_id,
                    new_block_id: block.block_id,
                });
            }
            group_owner.insert(group, block.block_id);
        }
        by_id.insert(block.block_id, block.clone());
    }
    Ok(by_id)
}

pub fn negotiate_protocol(
    kernel: AlsaKernelVersion,
    info: &UmpEndpointInfo,
    has_ump_node: bool,
    active_block_count: usize,
    policy: FallbackPolicy,
) -> Result<(UmpProtocolVersion, bool, Option<LegacyFallbackReason>), AlsaUmpSpecError> {
    validate_kernel_version(kernel)?;
    validate_endpoint_info(info)?;

    if matches!(policy, FallbackPolicy::ForceLegacyMidi1) {
        return Ok((
            UmpProtocolVersion::Midi1Legacy,
            true,
            Some(LegacyFallbackReason::ForcedByPolicy),
        ));
    }

    if !kernel.supports_alsa_ump_rawmidi() {
        if matches!(policy, FallbackPolicy::RequireMidi2Strict) {
            return Err(AlsaUmpSpecError::LegacyDowngradeForbidden {
                endpoint_id: info.endpoint_id.clone(),
            });
        }
        return Ok((
            UmpProtocolVersion::Midi1Legacy,
            true,
            Some(LegacyFallbackReason::KernelTooOld),
        ));
    }

    if !has_ump_node {
        if matches!(policy, FallbackPolicy::RequireMidi2Strict) {
            return Err(AlsaUmpSpecError::LegacyDowngradeForbidden {
                endpoint_id: info.endpoint_id.clone(),
            });
        }
        return Ok((
            UmpProtocolVersion::Midi1Legacy,
            true,
            Some(LegacyFallbackReason::EndpointMissingUmpNode),
        ));
    }

    if !info.supports_midi2_protocol() {
        if matches!(policy, FallbackPolicy::RequireMidi2Strict) {
            return Err(AlsaUmpSpecError::LegacyDowngradeForbidden {
                endpoint_id: info.endpoint_id.clone(),
            });
        }
        return Ok((
            UmpProtocolVersion::Midi1Ump,
            true,
            Some(LegacyFallbackReason::EndpointNoMidi2Bit),
        ));
    }

    if active_block_count == 0 {
        if matches!(policy, FallbackPolicy::RequireMidi2Strict) {
            return Err(AlsaUmpSpecError::LegacyDowngradeForbidden {
                endpoint_id: info.endpoint_id.clone(),
            });
        }
        return Ok((
            UmpProtocolVersion::Midi1Legacy,
            true,
            Some(LegacyFallbackReason::NoActiveFunctionBlocks),
        ));
    }

    Ok((UmpProtocolVersion::Midi2Ump, false, None))
}

pub fn build_endpoint_report(
    kernel: AlsaKernelVersion,
    info: &UmpEndpointInfo,
    blocks: &[FunctionBlockDescriptor],
    has_ump_node: bool,
    policy: FallbackPolicy,
) -> Result<EndpointDiscoveryReport, AlsaUmpSpecError> {
    validate_kernel_version(kernel)?;
    validate_endpoint_info(info)?;
    let validated_blocks = validate_function_blocks(&info.endpoint_id, blocks)?;
    let active_block_count = validated_blocks.values().filter(|b| b.active).count();

    let (selected_protocol, used_fallback, fallback_reason) =
        negotiate_protocol(kernel, info, has_ump_node, active_block_count, policy)?;

    let device_path = match selected_protocol {
        UmpProtocolVersion::Midi1Legacy => info.address.legacy_rawmidi_path(),
        UmpProtocolVersion::Midi1Ump | UmpProtocolVersion::Midi2Ump => {
            info.address.ump_device_path()
        }
    };

    let mut group_mappings = BTreeMap::new();
    let mut legacy_port_to_group = BTreeMap::new();
    let mut inactive_groups = BTreeSet::new();
    let mut next_legacy_port: u8 = 0;

    if matches!(selected_protocol, UmpProtocolVersion::Midi1Legacy) {
        let port_total = if info.legacy_port_count == 0 {
            1
        } else {
            info.legacy_port_count
        };
        for idx in 0..port_total {
            let group = idx;
            let mapping = UmpGroupMapping {
                group,
                block_id: idx,
                block_name: format!("旧版端口 {}", idx + 1),
                direction: UmpDirection::Bidirectional,
                active: true,
                protocol: UmpProtocolVersion::Midi1Legacy,
                midi1_compat: UmpMidi1CompatMode::Midi1LegacyRaw,
                legacy_port_index: Some(idx),
                daw_port_label: format!("{} / MIDI 1.0 端口 {}", info.name, idx + 1),
            };
            group_mappings.insert(group, mapping);
            legacy_port_to_group.insert(idx, group);
        }
    } else {
        for block in validated_blocks.values() {
            let (start, end) = block.group_range()?;
            for group in start..end {
                if group >= info.max_groups {
                    return Err(AlsaUmpSpecError::InvalidGroupRange {
                        first_group: block.first_group,
                        span: block.group_span,
                    });
                }
                let group_protocol = if matches!(selected_protocol, UmpProtocolVersion::Midi1Ump)
                    || block.is_midi1_only()
                {
                    UmpProtocolVersion::Midi1Ump
                } else {
                    UmpProtocolVersion::Midi2Ump
                };
                let legacy_port_index = if block.active && next_legacy_port < info.max_groups {
                    let assigned = next_legacy_port;
                    next_legacy_port = next_legacy_port.saturating_add(1);
                    legacy_port_to_group.insert(assigned, group);
                    Some(assigned)
                } else {
                    None
                };
                if !block.active {
                    inactive_groups.insert(group);
                }
                let mapping = UmpGroupMapping {
                    group,
                    block_id: block.block_id,
                    block_name: block.name.clone(),
                    direction: block.direction,
                    active: block.active,
                    protocol: group_protocol,
                    midi1_compat: block.midi1_compat,
                    legacy_port_index,
                    daw_port_label: format!("{} / 组 {} ({})", info.name, group + 1, block.name),
                };
                group_mappings.insert(group, mapping);
            }
        }
    }

    let active_group_count = group_mappings.values().filter(|m| m.active).count();
    if active_group_count == 0 {
        return Err(AlsaUmpSpecError::NoUsableGroup {
            endpoint_id: info.endpoint_id.clone(),
        });
    }

    let jr_timestamps_enabled =
        info.supports_jr_timestamps && matches!(selected_protocol, UmpProtocolVersion::Midi2Ump);

    Ok(EndpointDiscoveryReport {
        endpoint_id: info.endpoint_id.clone(),
        selected_protocol,
        device_path,
        used_fallback,
        fallback_reason,
        group_mappings,
        legacy_port_to_group,
        active_group_count,
        inactive_groups,
        jr_timestamps_enabled,
    })
}

#[derive(Debug, Clone, Default)]
pub struct AlsaUmpDiscoveryCatalog {
    endpoints: BTreeMap<String, UmpEndpointInfo>,
    ump_nodes: BTreeMap<String, bool>,
    blocks: BTreeMap<String, Vec<FunctionBlockDescriptor>>,
}

impl AlsaUmpDiscoveryCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_endpoint(
        &mut self,
        info: UmpEndpointInfo,
        has_ump_node: bool,
    ) -> Result<(), AlsaUmpSpecError> {
        validate_endpoint_info(&info)?;
        if self.endpoints.contains_key(&info.endpoint_id) {
            return Err(AlsaUmpSpecError::DuplicateEndpointId(info.endpoint_id));
        }
        let id = info.endpoint_id.clone();
        self.endpoints.insert(id.clone(), info);
        self.ump_nodes.insert(id.clone(), has_ump_node);
        self.blocks.entry(id).or_default();
        Ok(())
    }

    pub fn register_function_block(
        &mut self,
        endpoint_id: &str,
        block: FunctionBlockDescriptor,
    ) -> Result<(), AlsaUmpSpecError> {
        let info = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| AlsaUmpSpecError::EndpointNotFound(endpoint_id.to_string()))?;
        let mut candidate = self.blocks.get(endpoint_id).cloned().unwrap_or_default();
        candidate.push(block);
        let validated = validate_function_blocks(endpoint_id, &candidate)?;
        for entry in validated.values() {
            let (_, end) = entry.group_range()?;
            if end > info.max_groups {
                return Err(AlsaUmpSpecError::InvalidGroupRange {
                    first_group: entry.first_group,
                    span: entry.group_span,
                });
            }
        }
        self.blocks.insert(endpoint_id.to_string(), candidate);
        Ok(())
    }

    pub fn discover_endpoint(
        &self,
        endpoint_id: &str,
        kernel: AlsaKernelVersion,
        policy: FallbackPolicy,
    ) -> Result<EndpointDiscoveryReport, AlsaUmpSpecError> {
        let info = self
            .endpoints
            .get(endpoint_id)
            .ok_or_else(|| AlsaUmpSpecError::EndpointNotFound(endpoint_id.to_string()))?;
        let has_ump_node = self.ump_nodes.get(endpoint_id).copied().unwrap_or(false);
        let blocks = self
            .blocks
            .get(endpoint_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        build_endpoint_report(kernel, info, blocks, has_ump_node, policy)
    }

    pub fn discover_all(
        &self,
        kernel: AlsaKernelVersion,
        policy: FallbackPolicy,
    ) -> Result<DiscoverySummary, AlsaUmpSpecError> {
        validate_kernel_version(kernel)?;
        let mut reports = BTreeMap::new();
        let mut midi2_native_endpoints = 0;
        let mut midi1_ump_endpoints = 0;
        let mut legacy_fallback_endpoints = 0;
        let mut total_active_groups = 0;

        for endpoint_id in self.endpoints.keys() {
            let report = self.discover_endpoint(endpoint_id, kernel, policy)?;
            match report.selected_protocol {
                UmpProtocolVersion::Midi2Ump => midi2_native_endpoints += 1,
                UmpProtocolVersion::Midi1Ump => midi1_ump_endpoints += 1,
                UmpProtocolVersion::Midi1Legacy => legacy_fallback_endpoints += 1,
            }
            total_active_groups += report.active_group_count;
            reports.insert(endpoint_id.clone(), report);
        }

        Ok(DiscoverySummary {
            total_endpoints: reports.len(),
            midi2_native_endpoints,
            midi1_ump_endpoints,
            legacy_fallback_endpoints,
            total_active_groups,
            reports,
        })
    }

    pub fn resolve_legacy_port(
        &self,
        endpoint_id: &str,
        kernel: AlsaKernelVersion,
        policy: FallbackPolicy,
        legacy_port: u8,
    ) -> Result<u8, AlsaUmpSpecError> {
        let report = self.discover_endpoint(endpoint_id, kernel, policy)?;
        report
            .legacy_port_to_group
            .get(&legacy_port)
            .copied()
            .ok_or_else(|| AlsaUmpSpecError::InvalidLegacyPortIndex {
                endpoint_id: endpoint_id.to_string(),
                port_index: legacy_port,
            })
    }
}

pub fn ump_packet_word_count(message_type: u8) -> Option<usize> {
    match message_type {
        0x0 | 0x1 | 0x2 | 0x6 | 0x7 => Some(1),
        0x3 | 0x4 | 0x8 | 0x9 | 0xA => Some(2),
        0xB | 0xC => Some(3),
        0x5 | 0xD | 0xE | 0xF => Some(4),
        _ => None,
    }
}

pub fn extract_ump_group(word0: u32) -> u8 {
    ((word0 >> 24) & 0x0F) as u8
}

pub fn validate_ump_packet(words: &[u32]) -> Result<(u8, u8), AlsaUmpSpecError> {
    let first = match words.first().copied() {
        Some(value) => value,
        None => {
            return Err(AlsaUmpSpecError::InvalidMidi2PacketWords {
                packet_type: 0xFF,
                word_count: 0,
            });
        }
    };
    let message_type = ((first >> 28) & 0x0F) as u8;
    let expected = match ump_packet_word_count(message_type) {
        Some(size) => size,
        None => {
            return Err(AlsaUmpSpecError::InvalidMidi2PacketWords {
                packet_type: message_type,
                word_count: words.len(),
            });
        }
    };
    if words.len() != expected {
        return Err(AlsaUmpSpecError::InvalidMidi2PacketWords {
            packet_type: message_type,
            word_count: words.len(),
        });
    }
    Ok((message_type, extract_ump_group(first)))
}

pub fn encode_midi1_cv_to_ump(
    group: u8,
    status: u8,
    data1: u8,
    data2: u8,
) -> Result<u32, AlsaUmpSpecError> {
    if group >= max_group_count() {
        return Err(AlsaUmpSpecError::InvalidGroupRange {
            first_group: group,
            span: 1,
        });
    }
    let kind = status & 0xF0;
    if !(0x80..=0xE0).contains(&kind) {
        return Err(AlsaUmpSpecError::InvalidLegacyMidiStatus { status });
    }
    let word = (0x2u32 << 28)
        | (u32::from(group) << 24)
        | (u32::from(status) << 16)
        | (u32::from(data1 & 0x7F) << 8)
        | u32::from(data2 & 0x7F);
    Ok(word)
}

pub fn decode_ump_midi1_cv_to_legacy(word: u32) -> Result<(u8, u8, u8, u8), AlsaUmpSpecError> {
    let message_type = ((word >> 28) & 0x0F) as u8;
    if message_type != 0x2 {
        return Err(AlsaUmpSpecError::InvalidMidi2PacketWords {
            packet_type: message_type,
            word_count: 1,
        });
    }
    let group = extract_ump_group(word);
    let status = ((word >> 16) & 0xFF) as u8;
    let kind = status & 0xF0;
    if !(0x80..=0xE0).contains(&kind) {
        return Err(AlsaUmpSpecError::InvalidLegacyMidiStatus { status });
    }
    let data1 = ((word >> 8) & 0x7F) as u8;
    let data2 = (word & 0x7F) as u8;
    Ok((group, status, data1, data2))
}

#[cfg(test)]
mod tests;
