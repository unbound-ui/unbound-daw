use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const JACK_CLIENT_NAME_MAX_BYTES: usize = 64;
const JACK_PORT_SHORT_NAME_MAX_BYTES: usize = 256;
const JACK_PORT_FULL_NAME_MAX_BYTES: usize = 320;
const JACK_PORT_ALIAS_MAX_BYTES: usize = 320;
const JACK_MAX_ALIASES_PER_PORT: usize = 2;
const JACK_MAX_PORTS_LIMIT: usize = 4096;
const JACK_MAX_EDGES_LIMIT: usize = 16384;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortDirection {
    Input,
    Output,
}

impl JackPortDirection {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

impl fmt::Display for JackPortDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortType {
    Audio,
    Midi,
}

impl JackPortType {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::Audio => "音频",
            Self::Midi => "MIDI",
        }
    }
}

impl fmt::Display for JackPortType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_zh())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortLimits {
    pub max_client_name_bytes: usize,
    pub max_port_short_name_bytes: usize,
    pub max_full_name_bytes: usize,
    pub max_alias_bytes: usize,
    pub max_aliases_per_port: usize,
    pub max_ports: usize,
    pub max_edges: usize,
}

impl JackPortLimits {
    pub fn standard() -> Self {
        Self {
            max_client_name_bytes: JACK_CLIENT_NAME_MAX_BYTES,
            max_port_short_name_bytes: JACK_PORT_SHORT_NAME_MAX_BYTES,
            max_full_name_bytes: JACK_PORT_FULL_NAME_MAX_BYTES,
            max_alias_bytes: JACK_PORT_ALIAS_MAX_BYTES,
            max_aliases_per_port: JACK_MAX_ALIASES_PER_PORT,
            max_ports: JACK_MAX_PORTS_LIMIT,
            max_edges: JACK_MAX_EDGES_LIMIT,
        }
    }

    pub fn validate(&self) -> Result<(), JackPortSpecError> {
        if self.max_client_name_bytes == 0 || self.max_client_name_bytes > 512 {
            return Err(JackPortSpecError::InvalidLimits(
                "客户端名称最大字节数必须在 1..=512 范围内".to_string(),
            ));
        }
        if self.max_port_short_name_bytes == 0 || self.max_port_short_name_bytes > 1024 {
            return Err(JackPortSpecError::InvalidLimits(
                "端口短名称最大字节数必须在 1..=1024 范围内".to_string(),
            ));
        }
        if self.max_full_name_bytes < self.max_client_name_bytes + 2
            || self.max_full_name_bytes > 2048
        {
            return Err(JackPortSpecError::InvalidLimits(
                "端口全名最大字节数必须至少容纳客户端名与冒号且不超过 2048".to_string(),
            ));
        }
        if self.max_alias_bytes == 0 || self.max_alias_bytes > 2048 {
            return Err(JackPortSpecError::InvalidLimits(
                "端口别名最大字节数必须在 1..=2048 范围内".to_string(),
            ));
        }
        if self.max_aliases_per_port > 16 {
            return Err(JackPortSpecError::InvalidLimits(
                "单端口最大别名数不能超过 16".to_string(),
            ));
        }
        if self.max_ports == 0 || self.max_ports > 65536 {
            return Err(JackPortSpecError::InvalidLimits(
                "端口总数上限必须在 1..=65536 范围内".to_string(),
            ));
        }
        if self.max_edges > 262144 {
            return Err(JackPortSpecError::InvalidLimits(
                "连接边总数上限不能超过 262144".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for JackPortLimits {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortDescriptor {
    pub client_name: String,
    pub short_name: String,
    pub direction: JackPortDirection,
    pub port_type: JackPortType,
    pub aliases: Vec<String>,
}

impl JackPortDescriptor {
    pub fn new(
        client_name: impl Into<String>,
        short_name: impl Into<String>,
        direction: JackPortDirection,
        port_type: JackPortType,
    ) -> Self {
        Self {
            client_name: client_name.into(),
            short_name: short_name.into(),
            direction,
            port_type,
            aliases: Vec::new(),
        }
    }

    pub fn with_aliases<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn full_name(&self) -> String {
        format!("{}:{}", self.client_name, self.short_name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct JackPortEdge {
    pub source: String,
    pub target: String,
}

impl JackPortEdge {
    pub fn new(source: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JackEdgeOpOutcome {
    Applied,
    AlreadyConnected,
    NotConnected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackBatchReport {
    pub applied: usize,
    pub already_connected: usize,
    pub total_edges: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackGraphSnapshot {
    pub port_count: usize,
    pub alias_count: usize,
    pub edge_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackPortSpecError {
    InvalidLimits(String),
    EmptyClientName,
    ClientNameTooLong {
        name: String,
        len: usize,
        max: usize,
    },
    InvalidClientNameChar {
        name: String,
        ch: char,
    },
    EmptyPortShortName,
    PortShortNameTooLong {
        name: String,
        len: usize,
        max: usize,
    },
    InvalidPortShortNameChar {
        name: String,
        ch: char,
    },
    FullPortNameTooLong {
        full_name: String,
        len: usize,
        max: usize,
    },
    EmptyAlias {
        full_name: String,
    },
    AliasTooLong {
        full_name: String,
        alias: String,
        len: usize,
        max: usize,
    },
    InvalidAliasChar {
        full_name: String,
        alias: String,
        ch: char,
    },
    TooManyAliases {
        full_name: String,
        count: usize,
        max: usize,
    },
    DuplicateAliasInPort {
        full_name: String,
        alias: String,
    },
    DuplicateAliasGlobal {
        alias: String,
        existing_port: String,
        new_port: String,
    },
    AliasCollidesWithPortName {
        alias: String,
        port_name: String,
    },
    DuplicatePortName {
        full_name: String,
    },
    PortCapacityExceeded {
        count: usize,
        max: usize,
    },
    EdgeCapacityExceeded {
        count: usize,
        max: usize,
    },
    UnknownPort {
        role: String,
        port_name: String,
    },
    SelfConnection {
        port_name: String,
    },
    DirectionMismatch {
        source: String,
        source_dir: JackPortDirection,
        target: String,
        target_dir: JackPortDirection,
    },
    PortTypeMismatch {
        source: String,
        source_type: JackPortType,
        target: String,
        target_type: JackPortType,
    },
}

impl fmt::Display for JackPortSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits(detail) => write!(f, "JACK 端口规范限制非法：{detail}"),
            Self::EmptyClientName => f.write_str("JACK 客户端名称不能为空"),
            Self::ClientNameTooLong { name, len, max } => {
                write!(
                    f,
                    "JACK 客户端名称「{name}」长度 {len} 字节超出上限 {max} 字节"
                )
            }
            Self::InvalidClientNameChar { name, ch } => {
                write!(f, "JACK 客户端名称「{name}」包含非法字符「{ch:?}」")
            }
            Self::EmptyPortShortName => f.write_str("JACK 端口短名称不能为空"),
            Self::PortShortNameTooLong { name, len, max } => {
                write!(
                    f,
                    "JACK 端口短名称「{name}」长度 {len} 字节超出上限 {max} 字节"
                )
            }
            Self::InvalidPortShortNameChar { name, ch } => {
                write!(f, "JACK 端口短名称「{name}」包含非法字符「{ch:?}」")
            }
            Self::FullPortNameTooLong {
                full_name,
                len,
                max,
            } => {
                write!(
                    f,
                    "JACK 端口全名「{full_name}」长度 {len} 字节超出上限 {max} 字节"
                )
            }
            Self::EmptyAlias { full_name } => {
                write!(f, "端口「{full_name}」的别名不能为空")
            }
            Self::AliasTooLong {
                full_name,
                alias,
                len,
                max,
            } => {
                write!(
                    f,
                    "端口「{full_name}」的别名「{alias}」长度 {len} 字节超出上限 {max} 字节"
                )
            }
            Self::InvalidAliasChar {
                full_name,
                alias,
                ch,
            } => {
                write!(
                    f,
                    "端口「{full_name}」的别名「{alias}」包含非法字符「{ch:?}」"
                )
            }
            Self::TooManyAliases {
                full_name,
                count,
                max,
            } => {
                write!(f, "端口「{full_name}」的别名数量 {count} 超出上限 {max}")
            }
            Self::DuplicateAliasInPort { full_name, alias } => {
                write!(f, "端口「{full_name}」存在重复别名「{alias}」")
            }
            Self::DuplicateAliasGlobal {
                alias,
                existing_port,
                new_port,
            } => {
                write!(
                    f,
                    "别名「{alias}」不唯一：已被端口「{existing_port}」占用，无法分配给「{new_port}」"
                )
            }
            Self::AliasCollidesWithPortName { alias, port_name } => {
                write!(f, "别名「{alias}」与已有端口全名「{port_name}」冲突")
            }
            Self::DuplicatePortName { full_name } => {
                write!(f, "端口全名「{full_name}」已注册，不能重复登记")
            }
            Self::PortCapacityExceeded { count, max } => {
                write!(f, "端口数量 {count} 超出上限 {max}")
            }
            Self::EdgeCapacityExceeded { count, max } => {
                write!(f, "连接边数量 {count} 超出上限 {max}")
            }
            Self::UnknownPort { role, port_name } => {
                write!(f, "未找到{role}端口「{port_name}」")
            }
            Self::SelfConnection { port_name } => {
                write!(f, "禁止端口「{port_name}」自环连接")
            }
            Self::DirectionMismatch {
                source,
                source_dir,
                target,
                target_dir,
            } => {
                write!(
                    f,
                    "连接方向不匹配：仅允许输入到输出（In→Out），当前源端口「{source}」为{source_dir}，目标端口「{target}」为{target_dir}"
                )
            }
            Self::PortTypeMismatch {
                source,
                source_type,
                target,
                target_type,
            } => {
                write!(
                    f,
                    "端口类型不匹配：源端口「{source}」为{source_type}，目标端口「{target}」为{target_type}"
                )
            }
        }
    }
}

impl Error for JackPortSpecError {}

#[derive(Debug, Clone)]
pub struct JackPortConnectAliasSpec {
    limits: JackPortLimits,
    ports: BTreeMap<String, JackPortDescriptor>,
    alias_owner: BTreeMap<String, String>,
    edges: BTreeSet<JackPortEdge>,
}

impl JackPortConnectAliasSpec {
    pub fn new(limits: JackPortLimits) -> Result<Self, JackPortSpecError> {
        limits.validate()?;
        Ok(Self {
            limits,
            ports: BTreeMap::new(),
            alias_owner: BTreeMap::new(),
            edges: BTreeSet::new(),
        })
    }

    pub fn with_standard_limits() -> Self {
        Self {
            limits: JackPortLimits::standard(),
            ports: BTreeMap::new(),
            alias_owner: BTreeMap::new(),
            edges: BTreeSet::new(),
        }
    }

    pub fn limits(&self) -> &JackPortLimits {
        &self.limits
    }

    pub fn port_count(&self) -> usize {
        self.ports.len()
    }

    pub fn alias_count(&self) -> usize {
        self.alias_owner.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn resolve_port_name(&self, name_or_alias: &str) -> Option<&str> {
        if let Some((canonical, _)) = self.ports.get_key_value(name_or_alias) {
            return Some(canonical.as_str());
        }
        self.alias_owner.get(name_or_alias).map(String::as_str)
    }

    pub fn register_port(
        &mut self,
        descriptor: JackPortDescriptor,
    ) -> Result<String, JackPortSpecError> {
        if self.ports.len() >= self.limits.max_ports {
            return Err(JackPortSpecError::PortCapacityExceeded {
                count: self.ports.len().saturating_add(1),
                max: self.limits.max_ports,
            });
        }

        validate_client_name(&descriptor.client_name, self.limits.max_client_name_bytes)?;
        validate_port_short_name(
            &descriptor.short_name,
            self.limits.max_port_short_name_bytes,
        )?;

        let full_name = descriptor.full_name();
        validate_full_name(&full_name, self.limits.max_full_name_bytes)?;

        if self.ports.contains_key(&full_name) {
            return Err(JackPortSpecError::DuplicatePortName { full_name });
        }
        if let Some(existing_port) = self.alias_owner.get(&full_name) {
            return Err(JackPortSpecError::AliasCollidesWithPortName {
                alias: full_name.clone(),
                port_name: existing_port.clone(),
            });
        }

        if descriptor.aliases.len() > self.limits.max_aliases_per_port {
            return Err(JackPortSpecError::TooManyAliases {
                full_name,
                count: descriptor.aliases.len(),
                max: self.limits.max_aliases_per_port,
            });
        }

        let mut local_seen = BTreeSet::new();
        for alias in &descriptor.aliases {
            validate_alias_name(&full_name, alias, self.limits.max_alias_bytes)?;
            if !local_seen.insert(alias.as_str()) {
                return Err(JackPortSpecError::DuplicateAliasInPort {
                    full_name,
                    alias: alias.clone(),
                });
            }
            if alias == &full_name || self.ports.contains_key(alias) {
                return Err(JackPortSpecError::AliasCollidesWithPortName {
                    alias: alias.clone(),
                    port_name: full_name,
                });
            }
            if let Some(existing_port) = self.alias_owner.get(alias) {
                return Err(JackPortSpecError::DuplicateAliasGlobal {
                    alias: alias.clone(),
                    existing_port: existing_port.clone(),
                    new_port: full_name,
                });
            }
        }

        for alias in &descriptor.aliases {
            self.alias_owner.insert(alias.clone(), full_name.clone());
        }
        self.ports.insert(full_name.clone(), descriptor);
        Ok(full_name)
    }

    pub fn add_alias(&mut self, full_name: &str, alias: &str) -> Result<(), JackPortSpecError> {
        let canonical = self
            .resolve_port_name(full_name)
            .ok_or_else(|| JackPortSpecError::UnknownPort {
                role: "目标".to_string(),
                port_name: full_name.to_string(),
            })?
            .to_string();

        validate_alias_name(&canonical, alias, self.limits.max_alias_bytes)?;

        if alias == canonical || self.ports.contains_key(alias) {
            return Err(JackPortSpecError::AliasCollidesWithPortName {
                alias: alias.to_string(),
                port_name: canonical,
            });
        }

        if let Some(existing_port) = self.alias_owner.get(alias) {
            if existing_port == &canonical {
                return Err(JackPortSpecError::DuplicateAliasInPort {
                    full_name: canonical,
                    alias: alias.to_string(),
                });
            }
            return Err(JackPortSpecError::DuplicateAliasGlobal {
                alias: alias.to_string(),
                existing_port: existing_port.clone(),
                new_port: canonical,
            });
        }

        let current_count = self
            .ports
            .get(&canonical)
            .map_or(0, |port| port.aliases.len());
        if current_count >= self.limits.max_aliases_per_port {
            return Err(JackPortSpecError::TooManyAliases {
                full_name: canonical,
                count: current_count.saturating_add(1),
                max: self.limits.max_aliases_per_port,
            });
        }

        if let Some(port) = self.ports.get_mut(&canonical) {
            port.aliases.push(alias.to_string());
        }
        self.alias_owner.insert(alias.to_string(), canonical);
        Ok(())
    }

    pub fn connect_idempotent(
        &mut self,
        source: &str,
        target: &str,
    ) -> Result<JackEdgeOpOutcome, JackPortSpecError> {
        let (canonical_src, canonical_dst) = self.validate_connection(source, target)?;
        let edge = JackPortEdge {
            source: canonical_src,
            target: canonical_dst,
        };
        if self.edges.contains(&edge) {
            return Ok(JackEdgeOpOutcome::AlreadyConnected);
        }
        if self.edges.len() >= self.limits.max_edges {
            return Err(JackPortSpecError::EdgeCapacityExceeded {
                count: self.edges.len().saturating_add(1),
                max: self.limits.max_edges,
            });
        }
        self.edges.insert(edge);
        Ok(JackEdgeOpOutcome::Applied)
    }

    pub fn disconnect_idempotent(
        &mut self,
        source: &str,
        target: &str,
    ) -> Result<JackEdgeOpOutcome, JackPortSpecError> {
        let canonical_src = self
            .resolve_port_name(source)
            .ok_or_else(|| JackPortSpecError::UnknownPort {
                role: "源".to_string(),
                port_name: source.to_string(),
            })?
            .to_string();
        let canonical_dst = self
            .resolve_port_name(target)
            .ok_or_else(|| JackPortSpecError::UnknownPort {
                role: "目标".to_string(),
                port_name: target.to_string(),
            })?
            .to_string();
        let edge = JackPortEdge {
            source: canonical_src,
            target: canonical_dst,
        };
        if self.edges.remove(&edge) {
            Ok(JackEdgeOpOutcome::Applied)
        } else {
            Ok(JackEdgeOpOutcome::NotConnected)
        }
    }

    pub fn apply_connections_idempotent(
        &mut self,
        pairs: &[JackPortEdge],
    ) -> Result<JackBatchReport, JackPortSpecError> {
        let mut validated = Vec::with_capacity(pairs.len());
        let mut planned_new = BTreeSet::new();
        for pair in pairs {
            let (canonical_src, canonical_dst) =
                self.validate_connection(&pair.source, &pair.target)?;
            let edge = JackPortEdge {
                source: canonical_src,
                target: canonical_dst,
            };
            if !self.edges.contains(&edge) {
                planned_new.insert(edge.clone());
            }
            validated.push(edge);
        }

        if self.edges.len().saturating_add(planned_new.len()) > self.limits.max_edges {
            return Err(JackPortSpecError::EdgeCapacityExceeded {
                count: self.edges.len().saturating_add(planned_new.len()),
                max: self.limits.max_edges,
            });
        }

        let mut applied = 0usize;
        let mut already_connected = 0usize;
        for edge in validated {
            if self.edges.insert(edge) {
                applied = applied.saturating_add(1);
            } else {
                already_connected = already_connected.saturating_add(1);
            }
        }

        Ok(JackBatchReport {
            applied,
            already_connected,
            total_edges: self.edges.len(),
        })
    }

    pub fn validate_graph(&self) -> Result<JackGraphSnapshot, JackPortSpecError> {
        for (full_name, port) in &self.ports {
            validate_client_name(&port.client_name, self.limits.max_client_name_bytes)?;
            validate_port_short_name(&port.short_name, self.limits.max_port_short_name_bytes)?;
            validate_full_name(full_name, self.limits.max_full_name_bytes)?;
            if port.aliases.len() > self.limits.max_aliases_per_port {
                return Err(JackPortSpecError::TooManyAliases {
                    full_name: full_name.clone(),
                    count: port.aliases.len(),
                    max: self.limits.max_aliases_per_port,
                });
            }
        }

        for edge in &self.edges {
            self.validate_connection(&edge.source, &edge.target)?;
        }

        Ok(JackGraphSnapshot {
            port_count: self.ports.len(),
            alias_count: self.alias_owner.len(),
            edge_count: self.edges.len(),
            fingerprint: self.canonical_fingerprint(),
        })
    }

    pub fn is_connected(&self, source: &str, target: &str) -> bool {
        let Some(canonical_src) = self.resolve_port_name(source) else {
            return false;
        };
        let Some(canonical_dst) = self.resolve_port_name(target) else {
            return false;
        };
        let edge = JackPortEdge {
            source: canonical_src.to_string(),
            target: canonical_dst.to_string(),
        };
        self.edges.contains(&edge)
    }

    pub fn edges(&self) -> Vec<JackPortEdge> {
        self.edges.iter().cloned().collect()
    }

    pub fn ports(&self) -> Vec<&JackPortDescriptor> {
        self.ports.values().collect()
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        for (full_name, port) in &self.ports {
            hash = fnv1a_update(hash, b"P:");
            hash = fnv1a_update(hash, full_name.as_bytes());
            hash = fnv1a_update(hash, port.direction.as_zh().as_bytes());
            hash = fnv1a_update(hash, port.port_type.as_zh().as_bytes());
            hash = fnv1a_update(hash, b";");
        }
        for (alias, owner) in &self.alias_owner {
            hash = fnv1a_update(hash, b"A:");
            hash = fnv1a_update(hash, alias.as_bytes());
            hash = fnv1a_update(hash, b"=");
            hash = fnv1a_update(hash, owner.as_bytes());
            hash = fnv1a_update(hash, b";");
        }
        for edge in &self.edges {
            hash = fnv1a_update(hash, b"E:");
            hash = fnv1a_update(hash, edge.source.as_bytes());
            hash = fnv1a_update(hash, b"->");
            hash = fnv1a_update(hash, edge.target.as_bytes());
            hash = fnv1a_update(hash, b";");
        }
        hash
    }

    fn validate_connection(
        &self,
        source: &str,
        target: &str,
    ) -> Result<(String, String), JackPortSpecError> {
        let canonical_src = self
            .resolve_port_name(source)
            .ok_or_else(|| JackPortSpecError::UnknownPort {
                role: "源".to_string(),
                port_name: source.to_string(),
            })?
            .to_string();
        let canonical_dst = self
            .resolve_port_name(target)
            .ok_or_else(|| JackPortSpecError::UnknownPort {
                role: "目标".to_string(),
                port_name: target.to_string(),
            })?
            .to_string();

        if canonical_src == canonical_dst {
            return Err(JackPortSpecError::SelfConnection {
                port_name: canonical_src,
            });
        }

        let src_desc =
            self.ports
                .get(&canonical_src)
                .ok_or_else(|| JackPortSpecError::UnknownPort {
                    role: "源".to_string(),
                    port_name: canonical_src.clone(),
                })?;
        let dst_desc =
            self.ports
                .get(&canonical_dst)
                .ok_or_else(|| JackPortSpecError::UnknownPort {
                    role: "目标".to_string(),
                    port_name: canonical_dst.clone(),
                })?;

        if src_desc.direction != JackPortDirection::Input
            || dst_desc.direction != JackPortDirection::Output
        {
            return Err(JackPortSpecError::DirectionMismatch {
                source: canonical_src,
                source_dir: src_desc.direction,
                target: canonical_dst,
                target_dir: dst_desc.direction,
            });
        }

        if src_desc.port_type != dst_desc.port_type {
            return Err(JackPortSpecError::PortTypeMismatch {
                source: canonical_src,
                source_type: src_desc.port_type,
                target: canonical_dst,
                target_type: dst_desc.port_type,
            });
        }

        Ok((canonical_src, canonical_dst))
    }
}

fn validate_client_name(name: &str, max_bytes: usize) -> Result<(), JackPortSpecError> {
    if name.trim().is_empty() {
        return Err(JackPortSpecError::EmptyClientName);
    }
    if name.len() > max_bytes {
        return Err(JackPortSpecError::ClientNameTooLong {
            name: name.to_string(),
            len: name.len(),
            max: max_bytes,
        });
    }
    for ch in name.chars() {
        if ch.is_control() || ch == ':' {
            return Err(JackPortSpecError::InvalidClientNameChar {
                name: name.to_string(),
                ch,
            });
        }
    }
    Ok(())
}

fn validate_port_short_name(name: &str, max_bytes: usize) -> Result<(), JackPortSpecError> {
    if name.trim().is_empty() {
        return Err(JackPortSpecError::EmptyPortShortName);
    }
    if name.len() > max_bytes {
        return Err(JackPortSpecError::PortShortNameTooLong {
            name: name.to_string(),
            len: name.len(),
            max: max_bytes,
        });
    }
    for ch in name.chars() {
        if ch.is_control() || ch == ':' {
            return Err(JackPortSpecError::InvalidPortShortNameChar {
                name: name.to_string(),
                ch,
            });
        }
    }
    Ok(())
}

fn validate_full_name(full_name: &str, max_bytes: usize) -> Result<(), JackPortSpecError> {
    if full_name.len() > max_bytes {
        return Err(JackPortSpecError::FullPortNameTooLong {
            full_name: full_name.to_string(),
            len: full_name.len(),
            max: max_bytes,
        });
    }
    Ok(())
}

fn validate_alias_name(
    full_name: &str,
    alias: &str,
    max_bytes: usize,
) -> Result<(), JackPortSpecError> {
    if alias.trim().is_empty() {
        return Err(JackPortSpecError::EmptyAlias {
            full_name: full_name.to_string(),
        });
    }
    if alias.len() > max_bytes {
        return Err(JackPortSpecError::AliasTooLong {
            full_name: full_name.to_string(),
            alias: alias.to_string(),
            len: alias.len(),
            max: max_bytes,
        });
    }
    for ch in alias.chars() {
        if ch.is_control() {
            return Err(JackPortSpecError::InvalidAliasChar {
                full_name: full_name.to_string(),
                alias: alias.to_string(),
                ch,
            });
        }
    }
    Ok(())
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
