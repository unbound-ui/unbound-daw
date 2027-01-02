use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DIALECT_BIT_CLAP: u32 = 1 << 0;
const DIALECT_BIT_MIDI: u32 = 1 << 1;
const DIALECT_BIT_MIDI_MPE: u32 = 1 << 2;
const DIALECT_BIT_MIDI2: u32 = 1 << 3;
const DIALECT_ALL_KNOWN_BITS: u32 =
    DIALECT_BIT_CLAP | DIALECT_BIT_MIDI | DIALECT_BIT_MIDI_MPE | DIALECT_BIT_MIDI2;
const MAX_MIDI_CHANNELS: u8 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDialect {
    Clap,
    Midi,
    MidiMpe,
    Midi2,
}

impl NoteDialect {
    pub fn to_mask(self) -> u32 {
        match self {
            Self::Clap => DIALECT_BIT_CLAP,
            Self::Midi => DIALECT_BIT_MIDI,
            Self::MidiMpe => DIALECT_BIT_MIDI_MPE,
            Self::Midi2 => DIALECT_BIT_MIDI2,
        }
    }

    pub fn from_mask(mask: u32) -> Option<Self> {
        match mask {
            DIALECT_BIT_CLAP => Some(Self::Clap),
            DIALECT_BIT_MIDI => Some(Self::Midi),
            DIALECT_BIT_MIDI_MPE => Some(Self::MidiMpe),
            DIALECT_BIT_MIDI2 => Some(Self::Midi2),
            _ => None,
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Clap => "CLAP 原生音符",
            Self::Midi => "MIDI 1.0",
            Self::MidiMpe => "MIDI 1.0 MPE",
            Self::Midi2 => "MIDI 2.0",
        }
    }

    pub fn supports_poly_expression(self) -> bool {
        matches!(self, Self::Clap | Self::MidiMpe | Self::Midi2)
    }

    pub fn is_midi_family(self) -> bool {
        matches!(self, Self::Midi | Self::MidiMpe | Self::Midi2)
    }

    pub fn all() -> [Self; 4] {
        [Self::Clap, Self::Midi2, Self::MidiMpe, Self::Midi]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DialectMask(u32);

impl DialectMask {
    pub fn empty() -> Self {
        Self(0)
    }

    pub fn new(bits: u32) -> Self {
        Self(bits)
    }

    pub fn from_dialects(dialects: &[NoteDialect]) -> Self {
        let mut bits = 0_u32;
        for dialect in dialects {
            bits |= dialect.to_mask();
        }
        Self(bits)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, dialect: NoteDialect) -> bool {
        (self.0 & dialect.to_mask()) != 0
    }

    pub fn insert(&mut self, dialect: NoteDialect) {
        self.0 |= dialect.to_mask();
    }

    pub fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn unknown_bits(self) -> u32 {
        self.0 & !DIALECT_ALL_KNOWN_BITS
    }

    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn known_dialects(self) -> Vec<NoteDialect> {
        let mut result = Vec::new();
        for dialect in NoteDialect::all() {
            if self.contains(dialect) {
                result.push(dialect);
            }
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PortDirection {
    Input,
    Output,
}

impl PortDirection {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NotePortId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePortDescriptor {
    pub id: NotePortId,
    pub index: u32,
    pub direction: PortDirection,
    pub name: String,
    pub supported_dialects: DialectMask,
    pub preferred_dialect: Option<NoteDialect>,
    pub channel_count: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDialectPolicy {
    pub host_supported: DialectMask,
    pub priority_order: Vec<NoteDialect>,
    pub allow_fallback_to_midi: bool,
    pub require_preferred_if_supported: bool,
    pub max_input_ports: usize,
    pub max_output_ports: usize,
    pub max_routes: usize,
}

impl Default for HostDialectPolicy {
    fn default() -> Self {
        Self {
            host_supported: DialectMask::from_dialects(&NoteDialect::all()),
            priority_order: vec![
                NoteDialect::Clap,
                NoteDialect::Midi2,
                NoteDialect::MidiMpe,
                NoteDialect::Midi,
            ],
            allow_fallback_to_midi: true,
            require_preferred_if_supported: true,
            max_input_ports: 16,
            max_output_ports: 16,
            max_routes: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiatedPortDialect {
    pub port_id: NotePortId,
    pub direction: PortDirection,
    pub dialect: NoteDialect,
    pub used_preferred: bool,
    pub fallback_applied: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NegotiationReport {
    pub input_port_count: usize,
    pub output_port_count: usize,
    pub preferred_hit_count: usize,
    pub fallback_count: usize,
    pub dialect_counts: BTreeMap<NoteDialect, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TranslationPath {
    Direct,
    Midi1ToMidi2,
    Midi2ToMidi1,
    ClapToMidi1,
    Midi1ToClap,
    ClapToMidi2,
    Midi2ToClap,
    MpeToClap,
    ClapToMpe,
    Midi1ToMpe,
    MpeToMidi1,
    Midi2ToMpe,
    MpeToMidi2,
}

impl TranslationPath {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::Direct => "直通",
            Self::Midi1ToMidi2 => "MIDI 1.0 转 MIDI 2.0",
            Self::Midi2ToMidi1 => "MIDI 2.0 转 MIDI 1.0",
            Self::ClapToMidi1 => "CLAP 原生音符转 MIDI 1.0",
            Self::Midi1ToClap => "MIDI 1.0 转 CLAP 原生音符",
            Self::ClapToMidi2 => "CLAP 原生音符转 MIDI 2.0",
            Self::Midi2ToClap => "MIDI 2.0 转 CLAP 原生音符",
            Self::MpeToClap => "MIDI 1.0 MPE 转 CLAP 原生音符",
            Self::ClapToMpe => "CLAP 原生音符转 MIDI 1.0 MPE",
            Self::Midi1ToMpe => "MIDI 1.0 转 MIDI 1.0 MPE",
            Self::MpeToMidi1 => "MIDI 1.0 MPE 转 MIDI 1.0",
            Self::Midi2ToMpe => "MIDI 2.0 转 MIDI 1.0 MPE",
            Self::MpeToMidi2 => "MIDI 1.0 MPE 转 MIDI 2.0",
        }
    }

    pub fn is_lossy(self) -> bool {
        matches!(
            self,
            Self::Midi2ToMidi1
                | Self::ClapToMidi1
                | Self::MpeToMidi1
                | Self::ClapToMidi2
                | Self::Midi2ToMpe
                | Self::ClapToMpe
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRoute {
    pub route_id: String,
    pub source_port: NotePortId,
    pub target_port: NotePortId,
    pub channel_remap: BTreeMap<u8, u8>,
    pub allow_lossy_translation: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedRoute {
    pub route_id: String,
    pub source_port: NotePortId,
    pub target_port: NotePortId,
    pub source_dialect: NoteDialect,
    pub target_dialect: NoteDialect,
    pub translation: TranslationPath,
    pub channel_remap: BTreeMap<u8, u8>,
    pub is_lossy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePortRegistry {
    ports: BTreeMap<NotePortId, NotePortDescriptor>,
    negotiated: BTreeMap<NotePortId, NegotiatedPortDialect>,
    routes: BTreeMap<String, ValidatedRoute>,
}

impl NotePortRegistry {
    pub fn build(
        ports: &[NotePortDescriptor],
        routes: &[NoteRoute],
        policy: &HostDialectPolicy,
    ) -> Result<(Self, NegotiationReport), NotePortsSpecError> {
        let (negotiated, report) = negotiate_all_ports(ports, policy)?;
        let mut port_map = BTreeMap::new();
        for port in ports {
            port_map.insert(port.id, port.clone());
        }
        let validated_routes = validate_routing_table(routes, &port_map, &negotiated, policy)?;
        let registry = Self {
            ports: port_map,
            negotiated,
            routes: validated_routes,
        };
        Ok((registry, report))
    }

    pub fn ports(&self) -> &BTreeMap<NotePortId, NotePortDescriptor> {
        &self.ports
    }

    pub fn negotiated(&self) -> &BTreeMap<NotePortId, NegotiatedPortDialect> {
        &self.negotiated
    }

    pub fn routes(&self) -> &BTreeMap<String, ValidatedRoute> {
        &self.routes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotePortsSpecError {
    EmptyPortName {
        port_id: NotePortId,
    },
    DuplicatePortId {
        port_id: NotePortId,
    },
    DuplicatePortIndex {
        direction: PortDirection,
        index: u32,
    },
    EmptySupportedDialects {
        port_id: NotePortId,
    },
    UnknownDialectBits {
        context: String,
        bits: u32,
    },
    PreferredDialectNotSupported {
        port_id: NotePortId,
        preferred: NoteDialect,
    },
    InvalidChannelCount {
        port_id: NotePortId,
        channel_count: u8,
    },
    PortLimitExceeded {
        direction: PortDirection,
        actual: usize,
        limit: usize,
    },
    EmptyHostSupportedDialects,
    EmptyPriorityOrder,
    DuplicatePriorityDialect {
        dialect: NoteDialect,
    },
    NoCommonDialect {
        port_id: NotePortId,
    },
    FallbackDisallowed {
        port_id: NotePortId,
        dialect: NoteDialect,
    },
    RouteLimitExceeded {
        actual: usize,
        limit: usize,
    },
    EmptyRouteId,
    DuplicateRouteId {
        route_id: String,
    },
    MissingSourcePort {
        route_id: String,
        port_id: NotePortId,
    },
    MissingTargetPort {
        route_id: String,
        port_id: NotePortId,
    },
    InvalidRouteDirection {
        route_id: String,
        source_direction: PortDirection,
        target_direction: PortDirection,
    },
    SelfLoopRoute {
        route_id: String,
        port_id: NotePortId,
    },
    InvalidMidiChannel {
        route_id: String,
        channel: u8,
        limit: u8,
    },
    ChannelRemapConflict {
        route_id: String,
        target_channel: u8,
    },
    LossyTranslationDisallowed {
        route_id: String,
        translation: TranslationPath,
    },
    CycleDetected {
        port_id: NotePortId,
    },
}

impl fmt::Display for NotePortsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPortName { port_id } => {
                write!(f, "音符端口 {} 的名称不能为空", port_id.0)
            }
            Self::DuplicatePortId { port_id } => {
                write!(f, "检测到重复的音符端口标识: {}", port_id.0)
            }
            Self::DuplicatePortIndex { direction, index } => {
                write!(
                    f,
                    "{}方向检测到重复的端口序号: {}",
                    direction.name_zh(),
                    index
                )
            }
            Self::EmptySupportedDialects { port_id } => {
                write!(f, "音符端口 {} 未声明任何受支持的方言", port_id.0)
            }
            Self::UnknownDialectBits { context, bits } => {
                write!(f, "{}包含未知的方言位掩码: 0x{:X}", context, bits)
            }
            Self::PreferredDialectNotSupported { port_id, preferred } => {
                write!(
                    f,
                    "音符端口 {} 的首选方言“{}”不在其支持掩码中",
                    port_id.0,
                    preferred.name_zh()
                )
            }
            Self::InvalidChannelCount {
                port_id,
                channel_count,
            } => {
                write!(
                    f,
                    "音符端口 {} 的通道数 {} 超出有效范围",
                    port_id.0, channel_count
                )
            }
            Self::PortLimitExceeded {
                direction,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "{}方向端口数量 {} 超出上限 {}",
                    direction.name_zh(),
                    actual,
                    limit
                )
            }
            Self::EmptyHostSupportedDialects => {
                write!(f, "宿主支持的音符方言集合不能为空")
            }
            Self::EmptyPriorityOrder => {
                write!(f, "宿主方言协商优先级列表不能为空")
            }
            Self::DuplicatePriorityDialect { dialect } => {
                write!(f, "宿主方言优先级列表中存在重复项: {}", dialect.name_zh())
            }
            Self::NoCommonDialect { port_id } => {
                write!(f, "音符端口 {} 与宿主之间不存在兼容的方言", port_id.0)
            }
            Self::FallbackDisallowed { port_id, dialect } => {
                write!(
                    f,
                    "音符端口 {} 仅能协商为“{}”，但当前策略禁止回退至 MIDI",
                    port_id.0,
                    dialect.name_zh()
                )
            }
            Self::RouteLimitExceeded { actual, limit } => {
                write!(f, "音符路由数量 {} 超出上限 {}", actual, limit)
            }
            Self::EmptyRouteId => {
                write!(f, "音符路由标识不能为空")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "检测到重复的音符路由标识: {}", route_id)
            }
            Self::MissingSourcePort { route_id, port_id } => {
                write!(f, "路由“{}”的源端口 {} 不存在", route_id, port_id.0)
            }
            Self::MissingTargetPort { route_id, port_id } => {
                write!(f, "路由“{}”的目标端口 {} 不存在", route_id, port_id.0)
            }
            Self::InvalidRouteDirection {
                route_id,
                source_direction,
                target_direction,
            } => {
                write!(
                    f,
                    "路由“{}”的端口方向非法：源为{}，目标为{}",
                    route_id,
                    source_direction.name_zh(),
                    target_direction.name_zh()
                )
            }
            Self::SelfLoopRoute { route_id, port_id } => {
                write!(f, "路由“{}”不允许端口 {} 自环连接", route_id, port_id.0)
            }
            Self::InvalidMidiChannel {
                route_id,
                channel,
                limit,
            } => {
                write!(
                    f,
                    "路由“{}”的 MIDI 通道 {} 超出范围（最大 {}）",
                    route_id, channel, limit
                )
            }
            Self::ChannelRemapConflict {
                route_id,
                target_channel,
            } => {
                write!(
                    f,
                    "路由“{}”的通道重映射存在冲突，多个源通道映射到目标通道 {}",
                    route_id, target_channel
                )
            }
            Self::LossyTranslationDisallowed {
                route_id,
                translation,
            } => {
                write!(
                    f,
                    "路由“{}”需要有损转换“{}”，但当前路由禁止有损转换",
                    route_id,
                    translation.name_zh()
                )
            }
            Self::CycleDetected { port_id } => {
                write!(f, "多端口路由图中检测到环路，涉及端口 {}", port_id.0)
            }
        }
    }
}

impl Error for NotePortsSpecError {}

pub fn validate_port_descriptor(port: &NotePortDescriptor) -> Result<(), NotePortsSpecError> {
    if port.name.trim().is_empty() {
        return Err(NotePortsSpecError::EmptyPortName { port_id: port.id });
    }
    if port.supported_dialects.is_empty() {
        return Err(NotePortsSpecError::EmptySupportedDialects { port_id: port.id });
    }
    let unknown = port.supported_dialects.unknown_bits();
    if unknown != 0 {
        return Err(NotePortsSpecError::UnknownDialectBits {
            context: format!("音符端口 {}", port.id.0),
            bits: unknown,
        });
    }
    if let Some(preferred) = port.preferred_dialect
        && !port.supported_dialects.contains(preferred)
    {
        return Err(NotePortsSpecError::PreferredDialectNotSupported {
            port_id: port.id,
            preferred,
        });
    }
    if port.channel_count > MAX_MIDI_CHANNELS {
        return Err(NotePortsSpecError::InvalidChannelCount {
            port_id: port.id,
            channel_count: port.channel_count,
        });
    }
    let has_midi = port
        .supported_dialects
        .known_dialects()
        .into_iter()
        .any(NoteDialect::is_midi_family);
    if has_midi && port.channel_count == 0 {
        return Err(NotePortsSpecError::InvalidChannelCount {
            port_id: port.id,
            channel_count: port.channel_count,
        });
    }
    Ok(())
}

pub fn validate_host_policy(policy: &HostDialectPolicy) -> Result<(), NotePortsSpecError> {
    if policy.host_supported.is_empty() {
        return Err(NotePortsSpecError::EmptyHostSupportedDialects);
    }
    let unknown = policy.host_supported.unknown_bits();
    if unknown != 0 {
        return Err(NotePortsSpecError::UnknownDialectBits {
            context: "宿主策略".to_string(),
            bits: unknown,
        });
    }
    if policy.priority_order.is_empty() {
        return Err(NotePortsSpecError::EmptyPriorityOrder);
    }
    let mut seen = BTreeSet::new();
    for dialect in &policy.priority_order {
        if !seen.insert(*dialect) {
            return Err(NotePortsSpecError::DuplicatePriorityDialect { dialect: *dialect });
        }
    }
    Ok(())
}

pub fn negotiate_port_dialect(
    port: &NotePortDescriptor,
    policy: &HostDialectPolicy,
) -> Result<NegotiatedPortDialect, NotePortsSpecError> {
    validate_port_descriptor(port)?;
    validate_host_policy(policy)?;

    let common = port.supported_dialects.intersect(policy.host_supported);
    if common.is_empty() {
        return Err(NotePortsSpecError::NoCommonDialect { port_id: port.id });
    }

    if policy.require_preferred_if_supported
        && let Some(preferred) = port.preferred_dialect
        && common.contains(preferred)
    {
        if !policy.allow_fallback_to_midi && preferred.is_midi_family() {
            return Err(NotePortsSpecError::FallbackDisallowed {
                port_id: port.id,
                dialect: preferred,
            });
        }
        return Ok(NegotiatedPortDialect {
            port_id: port.id,
            direction: port.direction,
            dialect: preferred,
            used_preferred: true,
            fallback_applied: false,
        });
    }

    for dialect in &policy.priority_order {
        if common.contains(*dialect) {
            if !policy.allow_fallback_to_midi && dialect.is_midi_family() {
                continue;
            }
            let used_preferred = port.preferred_dialect == Some(*dialect);
            let fallback_applied = !used_preferred && dialect.is_midi_family();
            return Ok(NegotiatedPortDialect {
                port_id: port.id,
                direction: port.direction,
                dialect: *dialect,
                used_preferred,
                fallback_applied,
            });
        }
    }

    let first_common = common.known_dialects().into_iter().next();
    if let Some(dialect) = first_common {
        if !policy.allow_fallback_to_midi && dialect.is_midi_family() {
            return Err(NotePortsSpecError::FallbackDisallowed {
                port_id: port.id,
                dialect,
            });
        }
        let used_preferred = port.preferred_dialect == Some(dialect);
        let fallback_applied = !used_preferred && dialect.is_midi_family();
        return Ok(NegotiatedPortDialect {
            port_id: port.id,
            direction: port.direction,
            dialect,
            used_preferred,
            fallback_applied,
        });
    }

    Err(NotePortsSpecError::NoCommonDialect { port_id: port.id })
}

pub fn negotiate_all_ports(
    ports: &[NotePortDescriptor],
    policy: &HostDialectPolicy,
) -> Result<
    (
        BTreeMap<NotePortId, NegotiatedPortDialect>,
        NegotiationReport,
    ),
    NotePortsSpecError,
> {
    validate_host_policy(policy)?;

    let mut seen_ids = BTreeSet::new();
    let mut seen_indices = BTreeSet::new();
    let mut negotiated = BTreeMap::new();
    let mut report = NegotiationReport::default();

    for port in ports {
        if !seen_ids.insert(port.id) {
            return Err(NotePortsSpecError::DuplicatePortId { port_id: port.id });
        }
        if !seen_indices.insert((port.direction, port.index)) {
            return Err(NotePortsSpecError::DuplicatePortIndex {
                direction: port.direction,
                index: port.index,
            });
        }
        match port.direction {
            PortDirection::Input => report.input_port_count += 1,
            PortDirection::Output => report.output_port_count += 1,
        }
        let outcome = negotiate_port_dialect(port, policy)?;
        if outcome.used_preferred {
            report.preferred_hit_count += 1;
        }
        if outcome.fallback_applied {
            report.fallback_count += 1;
        }
        *report.dialect_counts.entry(outcome.dialect).or_insert(0) += 1;
        negotiated.insert(port.id, outcome);
    }

    if report.input_port_count > policy.max_input_ports {
        return Err(NotePortsSpecError::PortLimitExceeded {
            direction: PortDirection::Input,
            actual: report.input_port_count,
            limit: policy.max_input_ports,
        });
    }
    if report.output_port_count > policy.max_output_ports {
        return Err(NotePortsSpecError::PortLimitExceeded {
            direction: PortDirection::Output,
            actual: report.output_port_count,
            limit: policy.max_output_ports,
        });
    }

    Ok((negotiated, report))
}

pub fn resolve_translation_path(source: NoteDialect, target: NoteDialect) -> TranslationPath {
    match (source, target) {
        (NoteDialect::Clap, NoteDialect::Clap)
        | (NoteDialect::Midi, NoteDialect::Midi)
        | (NoteDialect::MidiMpe, NoteDialect::MidiMpe)
        | (NoteDialect::Midi2, NoteDialect::Midi2) => TranslationPath::Direct,
        (NoteDialect::Midi, NoteDialect::Midi2) => TranslationPath::Midi1ToMidi2,
        (NoteDialect::Midi2, NoteDialect::Midi) => TranslationPath::Midi2ToMidi1,
        (NoteDialect::Clap, NoteDialect::Midi) => TranslationPath::ClapToMidi1,
        (NoteDialect::Midi, NoteDialect::Clap) => TranslationPath::Midi1ToClap,
        (NoteDialect::Clap, NoteDialect::Midi2) => TranslationPath::ClapToMidi2,
        (NoteDialect::Midi2, NoteDialect::Clap) => TranslationPath::Midi2ToClap,
        (NoteDialect::MidiMpe, NoteDialect::Clap) => TranslationPath::MpeToClap,
        (NoteDialect::Clap, NoteDialect::MidiMpe) => TranslationPath::ClapToMpe,
        (NoteDialect::Midi, NoteDialect::MidiMpe) => TranslationPath::Midi1ToMpe,
        (NoteDialect::MidiMpe, NoteDialect::Midi) => TranslationPath::MpeToMidi1,
        (NoteDialect::Midi2, NoteDialect::MidiMpe) => TranslationPath::Midi2ToMpe,
        (NoteDialect::MidiMpe, NoteDialect::Midi2) => TranslationPath::MpeToMidi2,
    }
}

pub fn validate_channel_remap(
    route_id: &str,
    remap: &BTreeMap<u8, u8>,
    source_channels: u8,
    target_channels: u8,
) -> Result<(), NotePortsSpecError> {
    let mut used_targets = BTreeSet::new();
    for (&src_ch, &dst_ch) in remap {
        if src_ch >= source_channels {
            return Err(NotePortsSpecError::InvalidMidiChannel {
                route_id: route_id.to_string(),
                channel: src_ch,
                limit: source_channels.saturating_sub(1),
            });
        }
        if dst_ch >= target_channels {
            return Err(NotePortsSpecError::InvalidMidiChannel {
                route_id: route_id.to_string(),
                channel: dst_ch,
                limit: target_channels.saturating_sub(1),
            });
        }
        if !used_targets.insert(dst_ch) {
            return Err(NotePortsSpecError::ChannelRemapConflict {
                route_id: route_id.to_string(),
                target_channel: dst_ch,
            });
        }
    }
    Ok(())
}

pub fn validate_and_build_route(
    route: &NoteRoute,
    ports: &BTreeMap<NotePortId, NotePortDescriptor>,
    negotiated: &BTreeMap<NotePortId, NegotiatedPortDialect>,
) -> Result<ValidatedRoute, NotePortsSpecError> {
    if route.route_id.trim().is_empty() {
        return Err(NotePortsSpecError::EmptyRouteId);
    }
    if route.source_port == route.target_port {
        return Err(NotePortsSpecError::SelfLoopRoute {
            route_id: route.route_id.clone(),
            port_id: route.source_port,
        });
    }

    let source_desc =
        ports
            .get(&route.source_port)
            .ok_or_else(|| NotePortsSpecError::MissingSourcePort {
                route_id: route.route_id.clone(),
                port_id: route.source_port,
            })?;
    let target_desc =
        ports
            .get(&route.target_port)
            .ok_or_else(|| NotePortsSpecError::MissingTargetPort {
                route_id: route.route_id.clone(),
                port_id: route.target_port,
            })?;

    if source_desc.direction != PortDirection::Output
        || target_desc.direction != PortDirection::Input
    {
        return Err(NotePortsSpecError::InvalidRouteDirection {
            route_id: route.route_id.clone(),
            source_direction: source_desc.direction,
            target_direction: target_desc.direction,
        });
    }

    let source_neg = negotiated.get(&route.source_port).ok_or_else(|| {
        NotePortsSpecError::MissingSourcePort {
            route_id: route.route_id.clone(),
            port_id: route.source_port,
        }
    })?;
    let target_neg = negotiated.get(&route.target_port).ok_or_else(|| {
        NotePortsSpecError::MissingTargetPort {
            route_id: route.route_id.clone(),
            port_id: route.target_port,
        }
    })?;

    if !route.channel_remap.is_empty() {
        validate_channel_remap(
            &route.route_id,
            &route.channel_remap,
            source_desc.channel_count,
            target_desc.channel_count,
        )?;
    }

    let translation = resolve_translation_path(source_neg.dialect, target_neg.dialect);
    let is_lossy = translation.is_lossy();
    if is_lossy && !route.allow_lossy_translation {
        return Err(NotePortsSpecError::LossyTranslationDisallowed {
            route_id: route.route_id.clone(),
            translation,
        });
    }

    Ok(ValidatedRoute {
        route_id: route.route_id.clone(),
        source_port: route.source_port,
        target_port: route.target_port,
        source_dialect: source_neg.dialect,
        target_dialect: target_neg.dialect,
        translation,
        channel_remap: route.channel_remap.clone(),
        is_lossy,
    })
}

pub fn validate_routing_table(
    routes: &[NoteRoute],
    ports: &BTreeMap<NotePortId, NotePortDescriptor>,
    negotiated: &BTreeMap<NotePortId, NegotiatedPortDialect>,
    policy: &HostDialectPolicy,
) -> Result<BTreeMap<String, ValidatedRoute>, NotePortsSpecError> {
    if routes.len() > policy.max_routes {
        return Err(NotePortsSpecError::RouteLimitExceeded {
            actual: routes.len(),
            limit: policy.max_routes,
        });
    }

    let mut validated = BTreeMap::new();
    for route in routes {
        if validated.contains_key(&route.route_id) {
            return Err(NotePortsSpecError::DuplicateRouteId {
                route_id: route.route_id.clone(),
            });
        }
        let item = validate_and_build_route(route, ports, negotiated)?;
        validated.insert(route.route_id.clone(), item);
    }

    Ok(validated)
}

pub fn detect_port_cycles(
    port_links: &[(NotePortId, NotePortId)],
) -> Result<(), NotePortsSpecError> {
    let mut adjacency: BTreeMap<NotePortId, BTreeSet<NotePortId>> = BTreeMap::new();
    let mut nodes = BTreeSet::new();
    for &(from, to) in port_links {
        adjacency.entry(from).or_default().insert(to);
        nodes.insert(from);
        nodes.insert(to);
    }

    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();

    for node in nodes {
        if !visited.contains(&node) {
            dfs_check_cycle(node, &adjacency, &mut visiting, &mut visited)?;
        }
    }
    Ok(())
}

fn dfs_check_cycle(
    node: NotePortId,
    adjacency: &BTreeMap<NotePortId, BTreeSet<NotePortId>>,
    visiting: &mut BTreeSet<NotePortId>,
    visited: &mut BTreeSet<NotePortId>,
) -> Result<(), NotePortsSpecError> {
    visiting.insert(node);
    if let Some(neighbors) = adjacency.get(&node) {
        for &next in neighbors {
            if visiting.contains(&next) {
                return Err(NotePortsSpecError::CycleDetected { port_id: next });
            }
            if !visited.contains(&next) {
                dfs_check_cycle(next, adjacency, visiting, visited)?;
            }
        }
    }
    visiting.remove(&node);
    visited.insert(node);
    Ok(())
}

#[cfg(test)]
mod tests;
