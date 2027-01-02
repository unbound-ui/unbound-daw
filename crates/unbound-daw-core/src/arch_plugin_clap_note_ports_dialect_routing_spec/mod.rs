use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const KNOWN_DIALECT_BITS: u32 = 0b0000_1111;
const MAX_PORT_NAME_BYTES: usize = 256;
const DEFAULT_MAX_PORTS_PER_DIRECTION: usize = 64;
const FULL_MIDI_CHANNEL_MASK: u16 = 0xFFFF;
const MAX_MIDI_CHANNEL_INDEX: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NotePortDirection {
    Input,
    Output,
}

impl NotePortDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Output => "output",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDialect {
    Clap,
    Midi,
    MidiMpe,
    Midi2,
}

impl NoteDialect {
    pub fn all() -> [NoteDialect; 4] {
        [
            NoteDialect::Clap,
            NoteDialect::Midi2,
            NoteDialect::MidiMpe,
            NoteDialect::Midi,
        ]
    }

    pub fn bit(self) -> u32 {
        match self {
            Self::Clap => 1 << 0,
            Self::Midi => 1 << 1,
            Self::MidiMpe => 1 << 2,
            Self::Midi2 => 1 << 3,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clap => "CLAP",
            Self::Midi => "MIDI1",
            Self::MidiMpe => "MPE",
            Self::Midi2 => "MIDI2",
        }
    }

    pub fn supports_per_note_expression(self) -> bool {
        matches!(self, Self::Clap | Self::MidiMpe | Self::Midi2)
    }

    pub fn canonical_rank(self) -> u8 {
        match self {
            Self::Clap => 0,
            Self::Midi2 => 1,
            Self::MidiMpe => 2,
            Self::Midi => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct DialectMask(u32);

impl DialectMask {
    pub fn empty() -> Self {
        Self(0)
    }

    pub fn all() -> Self {
        Self(KNOWN_DIALECT_BITS)
    }

    pub fn from_raw(bits: u32) -> Result<Self, DialectRoutingError> {
        if bits & !KNOWN_DIALECT_BITS != 0 {
            return Err(DialectRoutingError::UnknownDialectBits { raw: bits });
        }
        Ok(Self(bits))
    }

    pub fn from_dialect(dialect: NoteDialect) -> Self {
        Self(dialect.bit())
    }

    pub fn from_dialects(dialects: &[NoteDialect]) -> Self {
        let mut mask = 0u32;
        for dialect in dialects {
            mask |= dialect.bit();
        }
        Self(mask)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, dialect: NoteDialect) -> bool {
        self.0 & dialect.bit() != 0
    }

    pub fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_single_bit(self) -> bool {
        self.0 != 0 && (self.0 & (self.0 - 1)) == 0
    }

    pub fn to_single_dialect(self) -> Option<NoteDialect> {
        if !self.is_single_bit() {
            return None;
        }
        for dialect in NoteDialect::all() {
            if self.contains(dialect) {
                return Some(dialect);
            }
        }
        None
    }

    pub fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn iter_dialects(self) -> Vec<NoteDialect> {
        let mut list = Vec::new();
        for dialect in NoteDialect::all() {
            if self.contains(dialect) {
                list.push(dialect);
            }
        }
        list
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialectRoutingError {
    UnknownDialectBits {
        raw: u32,
    },
    EmptyDialectMask,
    EmptyPortName {
        port_id: u32,
    },
    PortNameTooLong {
        port_id: u32,
        len: usize,
        max: usize,
    },
    PreferredDialectUnsupported {
        port_id: u32,
        preferred: NoteDialect,
        supported: u32,
    },
    DuplicatePortId {
        direction: NotePortDirection,
        port_id: u32,
    },
    PortLimitExceeded {
        direction: NotePortDirection,
        limit: usize,
    },
    PortNotFound {
        direction: NotePortDirection,
        port_id: u32,
    },
    EmptyHostDialects,
    DuplicateFallbackDialect {
        dialect: NoteDialect,
    },
    StrictPreferredUnavailable {
        port_id: u32,
        preferred: NoteDialect,
    },
    NoCompatibleDialect {
        port_id: u32,
        port_mask: u32,
        host_mask: u32,
    },
    InvalidChannelMask {
        port_id: u32,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    BridgePathUnavailable {
        port_id: u32,
        from: NoteDialect,
        to: NoteDialect,
    },
    RouteInvariantViolation {
        detail: String,
    },
}

impl fmt::Display for DialectRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownDialectBits { raw } => {
                write!(f, "包含未知的音符方言掩码位：0x{raw:08x}")
            }
            Self::EmptyDialectMask => {
                write!(f, "音符方言掩码不能为空")
            }
            Self::EmptyPortName { port_id } => {
                write!(f, "音符端口 {port_id} 的名称不能为空")
            }
            Self::PortNameTooLong { port_id, len, max } => {
                write!(
                    f,
                    "音符端口 {port_id} 名称长度 {len} 字节超出上限 {max} 字节"
                )
            }
            Self::PreferredDialectUnsupported {
                port_id,
                preferred,
                supported,
            } => {
                write!(
                    f,
                    "音符端口 {port_id} 的首选方言 {} 不在支持掩码 0x{supported:02x} 内",
                    preferred.as_str()
                )
            }
            Self::DuplicatePortId { direction, port_id } => {
                write!(
                    f,
                    "{}方向已存在重复的音符端口标识 {port_id}",
                    direction.label_zh()
                )
            }
            Self::PortLimitExceeded { direction, limit } => {
                write!(
                    f,
                    "{}方向音符端口数量已达上限 {limit}",
                    direction.label_zh()
                )
            }
            Self::PortNotFound { direction, port_id } => {
                write!(f, "未找到{}方向的音符端口 {port_id}", direction.label_zh())
            }
            Self::EmptyHostDialects => {
                write!(f, "宿主支持的音符方言掩码不能为空")
            }
            Self::DuplicateFallbackDialect { dialect } => {
                write!(f, "宿主回退优先级列表包含重复方言 {}", dialect.as_str())
            }
            Self::StrictPreferredUnavailable { port_id, preferred } => {
                write!(
                    f,
                    "严格模式下音符端口 {port_id} 的首选方言 {} 不可用",
                    preferred.as_str()
                )
            }
            Self::NoCompatibleDialect {
                port_id,
                port_mask,
                host_mask,
            } => {
                write!(
                    f,
                    "音符端口 {port_id} 与宿主无兼容方言：端口掩码 0x{port_mask:02x}，宿主掩码 0x{host_mask:02x}"
                )
            }
            Self::InvalidChannelMask { port_id } => {
                write!(f, "音符端口 {port_id} 的通道掩码不能为零")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道索引 {channel} 超出有效范围 0..=15")
            }
            Self::BridgePathUnavailable { port_id, from, to } => {
                write!(
                    f,
                    "音符端口 {port_id} 无法通过桥接从 {} 转换到 {}",
                    from.as_str(),
                    to.as_str()
                )
            }
            Self::RouteInvariantViolation { detail } => {
                write!(f, "音符端口路由不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for DialectRoutingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePortInfo {
    pub id: u32,
    pub direction: NotePortDirection,
    pub name: String,
    pub supported_dialects: DialectMask,
    pub preferred_dialect: NoteDialect,
    pub is_default: bool,
}

impl NotePortInfo {
    pub fn new(
        id: u32,
        direction: NotePortDirection,
        name: String,
        supported_dialects: DialectMask,
        preferred_dialect: NoteDialect,
        is_default: bool,
    ) -> Result<Self, DialectRoutingError> {
        let info = Self {
            id,
            direction,
            name,
            supported_dialects,
            preferred_dialect,
            is_default,
        };
        info.validate()?;
        Ok(info)
    }

    pub fn validate(&self) -> Result<(), DialectRoutingError> {
        if self.name.trim().is_empty() {
            return Err(DialectRoutingError::EmptyPortName { port_id: self.id });
        }
        if self.name.len() > MAX_PORT_NAME_BYTES {
            return Err(DialectRoutingError::PortNameTooLong {
                port_id: self.id,
                len: self.name.len(),
                max: MAX_PORT_NAME_BYTES,
            });
        }
        if self.supported_dialects.is_empty() {
            return Err(DialectRoutingError::EmptyDialectMask);
        }
        if !self.supported_dialects.contains(self.preferred_dialect) {
            return Err(DialectRoutingError::PreferredDialectUnsupported {
                port_id: self.id,
                preferred: self.preferred_dialect,
                supported: self.supported_dialects.bits(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDialectPolicy {
    pub supported_dialects: DialectMask,
    pub fallback_order: Vec<NoteDialect>,
    pub strict_preferred: bool,
    pub allow_bridge_conversion: bool,
    pub max_input_ports: usize,
    pub max_output_ports: usize,
    pub bridge_matrix: BTreeMap<NoteDialect, BTreeSet<NoteDialect>>,
}

impl HostDialectPolicy {
    pub fn standard() -> Self {
        let mut bridge_matrix = BTreeMap::new();
        bridge_matrix.insert(
            NoteDialect::Clap,
            [NoteDialect::Midi2, NoteDialect::MidiMpe, NoteDialect::Midi]
                .into_iter()
                .collect(),
        );
        bridge_matrix.insert(
            NoteDialect::Midi2,
            [NoteDialect::Clap, NoteDialect::MidiMpe, NoteDialect::Midi]
                .into_iter()
                .collect(),
        );
        bridge_matrix.insert(
            NoteDialect::MidiMpe,
            [NoteDialect::Midi, NoteDialect::Midi2]
                .into_iter()
                .collect(),
        );
        bridge_matrix.insert(
            NoteDialect::Midi,
            [NoteDialect::Midi2, NoteDialect::Clap]
                .into_iter()
                .collect(),
        );
        Self {
            supported_dialects: DialectMask::all(),
            fallback_order: vec![
                NoteDialect::Clap,
                NoteDialect::Midi2,
                NoteDialect::MidiMpe,
                NoteDialect::Midi,
            ],
            strict_preferred: false,
            allow_bridge_conversion: false,
            max_input_ports: DEFAULT_MAX_PORTS_PER_DIRECTION,
            max_output_ports: DEFAULT_MAX_PORTS_PER_DIRECTION,
            bridge_matrix,
        }
    }

    pub fn validate(&self) -> Result<(), DialectRoutingError> {
        if self.supported_dialects.is_empty() {
            return Err(DialectRoutingError::EmptyHostDialects);
        }
        let mut seen = BTreeSet::new();
        for dialect in &self.fallback_order {
            if !seen.insert(*dialect) {
                return Err(DialectRoutingError::DuplicateFallbackDialect { dialect: *dialect });
            }
        }
        Ok(())
    }

    fn effective_fallback_order(&self) -> Vec<NoteDialect> {
        let mut ordered = self.fallback_order.clone();
        for dialect in NoteDialect::all() {
            if !ordered.contains(&dialect) {
                ordered.push(dialect);
            }
        }
        ordered
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationOutcome {
    DirectPreferred {
        dialect: NoteDialect,
    },
    DirectFallback {
        requested: NoteDialect,
        selected: NoteDialect,
        rank: usize,
    },
    Bridged {
        source: NoteDialect,
        target: NoteDialect,
        lossy: bool,
    },
}

impl NegotiationOutcome {
    pub fn active_dialect(self) -> NoteDialect {
        match self {
            Self::DirectPreferred { dialect } => dialect,
            Self::DirectFallback { selected, .. } => selected,
            Self::Bridged { target, .. } => target,
        }
    }

    pub fn is_lossy(self) -> bool {
        match self {
            Self::Bridged { lossy, .. } => lossy,
            Self::DirectPreferred { .. } | Self::DirectFallback { .. } => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotePortRoute {
    pub port_id: u32,
    pub direction: NotePortDirection,
    pub port_index: usize,
    pub active_dialect: NoteDialect,
    pub effective_mask: DialectMask,
    pub outcome: NegotiationOutcome,
    pub channel_mask: u16,
    pub route_weight: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingAuditEntry {
    pub sequence: u64,
    pub direction: NotePortDirection,
    pub port_id: u32,
    pub outcome: NegotiationOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationBatchReport {
    pub input_routes: usize,
    pub output_routes: usize,
    pub direct_preferred_count: usize,
    pub fallback_count: usize,
    pub bridged_count: usize,
    pub aggregate_input_mask: DialectMask,
    pub aggregate_output_mask: DialectMask,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutingPlan {
    pub routes: BTreeMap<(NotePortDirection, u32), NotePortRoute>,
    pub report: NegotiationBatchReport,
}

#[derive(Debug, Clone)]
pub struct ClapNotePortsRouter {
    input_ports: BTreeMap<u32, NotePortInfo>,
    output_ports: BTreeMap<u32, NotePortInfo>,
    routes: BTreeMap<(NotePortDirection, u32), NotePortRoute>,
    audit_log: Vec<RoutingAuditEntry>,
    next_sequence: u64,
    max_input_ports: usize,
    max_output_ports: usize,
}

impl Default for ClapNotePortsRouter {
    fn default() -> Self {
        Self::new(
            DEFAULT_MAX_PORTS_PER_DIRECTION,
            DEFAULT_MAX_PORTS_PER_DIRECTION,
        )
    }
}

impl ClapNotePortsRouter {
    pub fn new(max_input_ports: usize, max_output_ports: usize) -> Self {
        Self {
            input_ports: BTreeMap::new(),
            output_ports: BTreeMap::new(),
            routes: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
            max_input_ports,
            max_output_ports,
        }
    }

    pub fn register_port(&mut self, port: NotePortInfo) -> Result<(), DialectRoutingError> {
        port.validate()?;
        let (map, limit) = match port.direction {
            NotePortDirection::Input => (&mut self.input_ports, self.max_input_ports),
            NotePortDirection::Output => (&mut self.output_ports, self.max_output_ports),
        };
        if map.contains_key(&port.id) {
            return Err(DialectRoutingError::DuplicatePortId {
                direction: port.direction,
                port_id: port.id,
            });
        }
        if map.len() >= limit {
            return Err(DialectRoutingError::PortLimitExceeded {
                direction: port.direction,
                limit,
            });
        }
        map.insert(port.id, port);
        Ok(())
    }

    pub fn unregister_port(
        &mut self,
        direction: NotePortDirection,
        port_id: u32,
    ) -> Result<NotePortInfo, DialectRoutingError> {
        let map = match direction {
            NotePortDirection::Input => &mut self.input_ports,
            NotePortDirection::Output => &mut self.output_ports,
        };
        let removed = map
            .remove(&port_id)
            .ok_or(DialectRoutingError::PortNotFound { direction, port_id })?;
        self.routes.remove(&(direction, port_id));
        Ok(removed)
    }

    pub fn port_count(&self, direction: NotePortDirection) -> usize {
        match direction {
            NotePortDirection::Input => self.input_ports.len(),
            NotePortDirection::Output => self.output_ports.len(),
        }
    }

    pub fn get_port(&self, direction: NotePortDirection, port_id: u32) -> Option<&NotePortInfo> {
        match direction {
            NotePortDirection::Input => self.input_ports.get(&port_id),
            NotePortDirection::Output => self.output_ports.get(&port_id),
        }
    }

    pub fn active_route(
        &self,
        direction: NotePortDirection,
        port_id: u32,
    ) -> Option<&NotePortRoute> {
        self.routes.get(&(direction, port_id))
    }

    pub fn audit_log(&self) -> &[RoutingAuditEntry] {
        &self.audit_log
    }

    pub fn clear_routes(&mut self) {
        self.routes.clear();
    }

    pub fn negotiate_port(
        &mut self,
        direction: NotePortDirection,
        port_id: u32,
        policy: &HostDialectPolicy,
    ) -> Result<NotePortRoute, DialectRoutingError> {
        policy.validate()?;
        let (map, port_index) = self.lookup_port_and_index(direction, port_id)?;
        let port = map
            .get(&port_id)
            .ok_or(DialectRoutingError::PortNotFound { direction, port_id })?;
        let existing_channel_mask = self
            .routes
            .get(&(direction, port_id))
            .map_or(FULL_MIDI_CHANNEL_MASK, |r| r.channel_mask);
        let route = negotiate_single_port(port, port_index, existing_channel_mask, policy)?;
        self.routes.insert((direction, port_id), route.clone());
        self.audit_log.push(RoutingAuditEntry {
            sequence: self.next_sequence,
            direction,
            port_id,
            outcome: route.outcome,
        });
        self.next_sequence = self.next_sequence.saturating_add(1);
        Ok(route)
    }

    pub fn rebuild_plan_for_policy(
        &self,
        policy: &HostDialectPolicy,
    ) -> Result<RoutingPlan, DialectRoutingError> {
        policy.validate()?;
        let mut next_routes = BTreeMap::new();
        let mut direct_preferred_count = 0usize;
        let mut fallback_count = 0usize;
        let mut bridged_count = 0usize;
        let mut input_routes = 0usize;
        let mut output_routes = 0usize;
        let mut aggregate_input_mask = DialectMask::empty();
        let mut aggregate_output_mask = DialectMask::empty();

        for (index, port) in self.input_ports.values().enumerate() {
            let mask = self
                .routes
                .get(&(NotePortDirection::Input, port.id))
                .map_or(FULL_MIDI_CHANNEL_MASK, |r| r.channel_mask);
            let route = negotiate_single_port(port, index, mask, policy)?;
            tally_outcome(
                route.outcome,
                &mut direct_preferred_count,
                &mut fallback_count,
                &mut bridged_count,
            );
            aggregate_input_mask = aggregate_input_mask.union(route.effective_mask);
            input_routes += 1;
            next_routes.insert((NotePortDirection::Input, port.id), route);
        }

        for (index, port) in self.output_ports.values().enumerate() {
            let mask = self
                .routes
                .get(&(NotePortDirection::Output, port.id))
                .map_or(FULL_MIDI_CHANNEL_MASK, |r| r.channel_mask);
            let route = negotiate_single_port(port, index, mask, policy)?;
            tally_outcome(
                route.outcome,
                &mut direct_preferred_count,
                &mut fallback_count,
                &mut bridged_count,
            );
            aggregate_output_mask = aggregate_output_mask.union(route.effective_mask);
            output_routes += 1;
            next_routes.insert((NotePortDirection::Output, port.id), route);
        }

        Ok(RoutingPlan {
            routes: next_routes,
            report: NegotiationBatchReport {
                input_routes,
                output_routes,
                direct_preferred_count,
                fallback_count,
                bridged_count,
                aggregate_input_mask,
                aggregate_output_mask,
            },
        })
    }

    pub fn negotiate_all(
        &mut self,
        policy: &HostDialectPolicy,
    ) -> Result<NegotiationBatchReport, DialectRoutingError> {
        let plan = self.rebuild_plan_for_policy(policy)?;
        for ((direction, port_id), route) in &plan.routes {
            self.audit_log.push(RoutingAuditEntry {
                sequence: self.next_sequence,
                direction: *direction,
                port_id: *port_id,
                outcome: route.outcome,
            });
            self.next_sequence = self.next_sequence.saturating_add(1);
        }
        self.routes = plan.routes;
        Ok(plan.report)
    }

    pub fn assign_channel_mask(
        &mut self,
        direction: NotePortDirection,
        port_id: u32,
        channel_mask: u16,
    ) -> Result<(), DialectRoutingError> {
        if channel_mask == 0 {
            return Err(DialectRoutingError::InvalidChannelMask { port_id });
        }
        let route = self
            .routes
            .get_mut(&(direction, port_id))
            .ok_or(DialectRoutingError::PortNotFound { direction, port_id })?;
        route.channel_mask = channel_mask;
        Ok(())
    }

    pub fn resolve_targets(
        &self,
        direction: NotePortDirection,
        dialect_filter: DialectMask,
        channel: Option<u8>,
    ) -> Result<Vec<u32>, DialectRoutingError> {
        if let Some(ch) = channel
            && ch > MAX_MIDI_CHANNEL_INDEX
        {
            return Err(DialectRoutingError::InvalidMidiChannel { channel: ch });
        }
        let mut matched = Vec::new();
        for ((route_dir, port_id), route) in &self.routes {
            if *route_dir != direction {
                continue;
            }
            if !dialect_filter.is_empty() && !dialect_filter.contains(route.active_dialect) {
                continue;
            }
            if let Some(ch) = channel {
                let bit = 1u16 << ch;
                if route.channel_mask & bit == 0 {
                    continue;
                }
            }
            matched.push((*port_id, route.route_weight, route.port_index));
        }
        matched.sort_by_key(|entry| (core::cmp::Reverse(entry.1), entry.2, entry.0));
        Ok(matched.into_iter().map(|entry| entry.0).collect())
    }

    pub fn compute_aggregate_mask(&self, direction: NotePortDirection) -> DialectMask {
        let mut aggregate = DialectMask::empty();
        for ((route_dir, _), route) in &self.routes {
            if *route_dir == direction {
                aggregate = aggregate.union(route.effective_mask);
            }
        }
        aggregate
    }

    pub fn validate_invariants(&self) -> Result<(), DialectRoutingError> {
        for ((direction, port_id), route) in &self.routes {
            let port = self.get_port(*direction, *port_id).ok_or_else(|| {
                DialectRoutingError::RouteInvariantViolation {
                    detail: format!(
                        "路由条目 ({}, {port_id}) 没有对应的已注册端口",
                        direction.label_zh()
                    ),
                }
            })?;
            if route.port_id != port.id || route.direction != port.direction {
                return Err(DialectRoutingError::RouteInvariantViolation {
                    detail: format!(
                        "路由条目 ({}, {port_id}) 的键与端口字段不一致",
                        direction.label_zh()
                    ),
                });
            }
            if route.channel_mask == 0 {
                return Err(DialectRoutingError::RouteInvariantViolation {
                    detail: format!("端口 {port_id} 的通道掩码为零"),
                });
            }
            if route.effective_mask.is_empty() {
                return Err(DialectRoutingError::RouteInvariantViolation {
                    detail: format!("端口 {port_id} 的有效方言掩码为空"),
                });
            }
            if route.active_dialect != route.outcome.active_dialect() {
                return Err(DialectRoutingError::RouteInvariantViolation {
                    detail: format!("端口 {port_id} 的激活方言与协商结果不一致"),
                });
            }
        }
        let mut prev_seq = 0u64;
        for entry in &self.audit_log {
            if entry.sequence <= prev_seq {
                return Err(DialectRoutingError::RouteInvariantViolation {
                    detail: format!("审计序号 {} 未保持严格递增", entry.sequence),
                });
            }
            prev_seq = entry.sequence;
        }
        Ok(())
    }

    fn lookup_port_and_index(
        &self,
        direction: NotePortDirection,
        port_id: u32,
    ) -> Result<(&BTreeMap<u32, NotePortInfo>, usize), DialectRoutingError> {
        let map = match direction {
            NotePortDirection::Input => &self.input_ports,
            NotePortDirection::Output => &self.output_ports,
        };
        let index = map
            .keys()
            .position(|key| *key == port_id)
            .ok_or(DialectRoutingError::PortNotFound { direction, port_id })?;
        Ok((map, index))
    }
}

fn negotiate_single_port(
    port: &NotePortInfo,
    port_index: usize,
    channel_mask: u16,
    policy: &HostDialectPolicy,
) -> Result<NotePortRoute, DialectRoutingError> {
    if channel_mask == 0 {
        return Err(DialectRoutingError::InvalidChannelMask { port_id: port.id });
    }
    let intersection = port.supported_dialects.intersect(policy.supported_dialects);
    let outcome = if intersection.contains(port.preferred_dialect) {
        NegotiationOutcome::DirectPreferred {
            dialect: port.preferred_dialect,
        }
    } else if policy.strict_preferred {
        return Err(DialectRoutingError::StrictPreferredUnavailable {
            port_id: port.id,
            preferred: port.preferred_dialect,
        });
    } else if !intersection.is_empty() {
        let order = policy.effective_fallback_order();
        let mut chosen = None;
        for (rank, candidate) in order.into_iter().enumerate() {
            if intersection.contains(candidate) {
                chosen = Some((candidate, rank));
                break;
            }
        }
        match chosen {
            Some((selected, rank)) => NegotiationOutcome::DirectFallback {
                requested: port.preferred_dialect,
                selected,
                rank,
            },
            None => {
                return Err(DialectRoutingError::NoCompatibleDialect {
                    port_id: port.id,
                    port_mask: port.supported_dialects.bits(),
                    host_mask: policy.supported_dialects.bits(),
                });
            }
        }
    } else if policy.allow_bridge_conversion {
        resolve_bridge_outcome(port, policy)?
    } else {
        return Err(DialectRoutingError::NoCompatibleDialect {
            port_id: port.id,
            port_mask: port.supported_dialects.bits(),
            host_mask: policy.supported_dialects.bits(),
        });
    };

    let active_dialect = outcome.active_dialect();
    let effective_mask = if matches!(outcome, NegotiationOutcome::Bridged { .. }) {
        DialectMask::from_dialect(active_dialect)
    } else {
        intersection
    };
    let route_weight = compute_route_weight(port.is_default, active_dialect, outcome);

    Ok(NotePortRoute {
        port_id: port.id,
        direction: port.direction,
        port_index,
        active_dialect,
        effective_mask,
        outcome,
        channel_mask,
        route_weight,
    })
}

fn resolve_bridge_outcome(
    port: &NotePortInfo,
    policy: &HostDialectPolicy,
) -> Result<NegotiationOutcome, DialectRoutingError> {
    let source = port.preferred_dialect;
    let allowed_targets =
        policy
            .bridge_matrix
            .get(&source)
            .ok_or(DialectRoutingError::BridgePathUnavailable {
                port_id: port.id,
                from: source,
                to: NoteDialect::Midi,
            })?;
    for target in policy.effective_fallback_order() {
        if policy.supported_dialects.contains(target) && allowed_targets.contains(&target) {
            let lossy =
                source.supports_per_note_expression() && !target.supports_per_note_expression();
            return Ok(NegotiationOutcome::Bridged {
                source,
                target,
                lossy,
            });
        }
    }
    Err(DialectRoutingError::BridgePathUnavailable {
        port_id: port.id,
        from: source,
        to: NoteDialect::Midi,
    })
}

fn compute_route_weight(
    is_default: bool,
    active_dialect: NoteDialect,
    outcome: NegotiationOutcome,
) -> u32 {
    let default_bonus = if is_default { 100 } else { 0 };
    let mode_bonus = match outcome {
        NegotiationOutcome::DirectPreferred { .. } => 40,
        NegotiationOutcome::DirectFallback { .. } => 20,
        NegotiationOutcome::Bridged { lossy: false, .. } => 10,
        NegotiationOutcome::Bridged { lossy: true, .. } => 5,
    };
    let dialect_bonus = u32::from(4u8.saturating_sub(active_dialect.canonical_rank()));
    default_bonus + mode_bonus + dialect_bonus
}

fn tally_outcome(
    outcome: NegotiationOutcome,
    direct_preferred_count: &mut usize,
    fallback_count: &mut usize,
    bridged_count: &mut usize,
) {
    match outcome {
        NegotiationOutcome::DirectPreferred { .. } => *direct_preferred_count += 1,
        NegotiationOutcome::DirectFallback { .. } => *fallback_count += 1,
        NegotiationOutcome::Bridged { .. } => *bridged_count += 1,
    }
}

#[cfg(test)]
mod tests;
