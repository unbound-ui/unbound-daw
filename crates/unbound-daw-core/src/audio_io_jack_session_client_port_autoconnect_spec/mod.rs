use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackAutoconnectError {
    EmptyClientName,
    EmptyPortName,
    InvalidFullPortName(String),
    DuplicatePort(String),
    PortNotFound(String),
    DirectionMismatch { source: String, target: String },
    PortTypeMismatch { source: String, target: String },
    SelfConnectionForbidden(String),
    InvalidReconnectPolicy(String),
    MaxConnectionsExceeded { limit: usize, requested: usize },
}

impl fmt::Display for JackAutoconnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClientName => write!(f, "客户端名称不能为空"),
            Self::EmptyPortName => write!(f, "端口名称不能为空"),
            Self::InvalidFullPortName(name) => {
                write!(
                    f,
                    "完整端口名称格式无效，须为客户端名加冒号加端口名：{name}"
                )
            }
            Self::DuplicatePort(name) => write!(f, "存在重复注册的端口：{name}"),
            Self::PortNotFound(name) => write!(f, "未找到指定的端口：{name}"),
            Self::DirectionMismatch { source, target } => {
                write!(f, "端口方向不匹配，无法从 {source} 连接到 {target}")
            }
            Self::PortTypeMismatch { source, target } => {
                write!(f, "端口数据类型不匹配，无法从 {source} 连接到 {target}")
            }
            Self::SelfConnectionForbidden(name) => {
                write!(f, "禁止端口自连接：{name}")
            }
            Self::InvalidReconnectPolicy(msg) => {
                write!(f, "重连策略参数无效：{msg}")
            }
            Self::MaxConnectionsExceeded { limit, requested } => {
                write!(
                    f,
                    "连接数超出上限：允许最多 {limit} 条，实际请求 {requested} 条"
                )
            }
        }
    }
}

impl Error for JackAutoconnectError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JackPortKind {
    AudioFloat32,
    MidiRaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct JackPortFlags {
    pub is_physical: bool,
    pub can_monitor: bool,
    pub is_terminal: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackPortDescriptor {
    pub client_name: String,
    pub port_name: String,
    pub direction: JackPortDirection,
    pub kind: JackPortKind,
    pub flags: JackPortFlags,
    pub aliases: Vec<String>,
    pub channel_index: Option<u16>,
}

impl JackPortDescriptor {
    pub fn full_name(&self) -> String {
        format!("{}:{}", self.client_name, self.port_name)
    }

    pub fn validate(&self) -> Result<(), JackAutoconnectError> {
        if self.client_name.trim().is_empty() {
            return Err(JackAutoconnectError::EmptyClientName);
        }
        if self.port_name.trim().is_empty() {
            return Err(JackAutoconnectError::EmptyPortName);
        }
        Ok(())
    }

    pub fn is_physical_port(&self) -> bool {
        self.flags.is_physical
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct JackConnectionEdge {
    pub source: String,
    pub target: String,
}

impl JackConnectionEdge {
    pub fn new(source: impl Into<String>, target: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            target: target.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackTopologySnapshot {
    pub session_epoch: u64,
    pub client_name: String,
    pub ports: BTreeMap<String, JackPortDescriptor>,
    pub connections: BTreeSet<JackConnectionEdge>,
}

impl JackTopologySnapshot {
    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        hash = fnv1a_update_u64(hash, self.session_epoch);
        hash = fnv1a_update_str(hash, &self.client_name);
        for (name, port) in &self.ports {
            hash = fnv1a_update_str(hash, name);
            hash = fnv1a_update_u8(
                hash,
                match port.direction {
                    JackPortDirection::Input => 1,
                    JackPortDirection::Output => 2,
                },
            );
            hash = fnv1a_update_u8(
                hash,
                match port.kind {
                    JackPortKind::AudioFloat32 => 1,
                    JackPortKind::MidiRaw => 2,
                },
            );
            hash = fnv1a_update_u8(hash, u8::from(port.flags.is_physical));
            for alias in &port.aliases {
                hash = fnv1a_update_str(hash, alias);
            }
        }
        for edge in &self.connections {
            hash = fnv1a_update_str(hash, &edge.source);
            hash = fnv1a_update_str(hash, &edge.target);
        }
        hash
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AliasMatchMode {
    ExactFullName,
    ExactAlias,
    NormalizedAlias,
    PrefixOrChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoConnectMode {
    Disabled,
    PhysicalOnly,
    PreferSavedThenPhysical,
    StrictSavedOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalPairRule {
    pub client_port_pattern: String,
    pub direction: JackPortDirection,
    pub kind: JackPortKind,
    pub preferred_target_aliases: Vec<String>,
    pub fallback_to_physical_order: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoconnectConfig {
    pub client_name: String,
    pub mode: AutoConnectMode,
    pub alias_match_priority: Vec<AliasMatchMode>,
    pub allow_non_physical_fallback: bool,
    pub max_connections: usize,
    pub reconnect_max_retries: u32,
    pub reconnect_base_backoff_ms: u64,
    pub reconnect_max_backoff_ms: u64,
}

impl AutoconnectConfig {
    pub fn validate(&self) -> Result<(), JackAutoconnectError> {
        if self.client_name.trim().is_empty() {
            return Err(JackAutoconnectError::EmptyClientName);
        }
        if self.max_connections == 0 {
            return Err(JackAutoconnectError::InvalidReconnectPolicy(
                "最大连接数必须大于零".to_string(),
            ));
        }
        if self.reconnect_base_backoff_ms == 0 {
            return Err(JackAutoconnectError::InvalidReconnectPolicy(
                "基础退避时长必须大于零毫秒".to_string(),
            ));
        }
        if self.reconnect_max_backoff_ms < self.reconnect_base_backoff_ms {
            return Err(JackAutoconnectError::InvalidReconnectPolicy(
                "最大退避时长不能小于基础退避时长".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchSource {
    SavedExact,
    SavedAlias,
    SavedNormalizedAlias,
    RulePreferredAlias,
    PhysicalChannelOrder,
    FallbackAnyMatching,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedConnection {
    pub source: String,
    pub target: String,
    pub match_source: MatchSource,
    pub matched_alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedPort {
    pub port: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoconnectPlan {
    pub connections: Vec<PlannedConnection>,
    pub skipped: Vec<SkippedPort>,
    pub conflict_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JackSessionState {
    Connected,
    Disconnected,
    Reconnecting { attempt: u32, next_backoff_ms: u64 },
    Restored,
    Degraded,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    KeepActive,
    CaptureSnapshotAndWait {
        backoff_ms: u64,
    },
    RetryReconnect {
        attempt: u32,
        backoff_ms: u64,
    },
    ApplyRestoredGraph {
        edges_to_connect: Vec<JackConnectionEdge>,
        missing_ports: Vec<String>,
    },
    AbortRecovery {
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackReconnectReport {
    pub restored_edges: Vec<JackConnectionEdge>,
    pub remapped_by_alias: BTreeMap<String, String>,
    pub unresolved_edges: Vec<JackConnectionEdge>,
    pub missing_ports: Vec<String>,
    pub state: JackSessionState,
    pub recovery_ratio_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JackSessionRecoveryController {
    config: AutoconnectConfig,
    state: JackSessionState,
    last_snapshot: Option<JackTopologySnapshot>,
    current_attempt: u32,
}

impl JackSessionRecoveryController {
    pub fn new(config: AutoconnectConfig) -> Result<Self, JackAutoconnectError> {
        config.validate()?;
        Ok(Self {
            config,
            state: JackSessionState::Connected,
            last_snapshot: None,
            current_attempt: 0,
        })
    }

    pub fn state(&self) -> &JackSessionState {
        &self.state
    }

    pub fn last_snapshot(&self) -> Option<&JackTopologySnapshot> {
        self.last_snapshot.as_ref()
    }

    pub fn snapshot_topology(
        &mut self,
        epoch: u64,
        ports: &[JackPortDescriptor],
        connections: &[JackConnectionEdge],
    ) -> Result<JackTopologySnapshot, JackAutoconnectError> {
        let port_map = index_and_validate_ports(ports)?;
        let mut edge_set = BTreeSet::new();
        for edge in connections {
            validate_edge_against_ports(edge, &port_map)?;
            edge_set.insert(edge.clone());
        }
        let snapshot = JackTopologySnapshot {
            session_epoch: epoch,
            client_name: self.config.client_name.clone(),
            ports: port_map,
            connections: edge_set,
        };
        self.last_snapshot = Some(snapshot.clone());
        self.state = JackSessionState::Connected;
        self.current_attempt = 0;
        Ok(snapshot)
    }

    pub fn on_server_shutdown(&mut self) -> RecoveryAction {
        self.current_attempt = 0;
        self.state = JackSessionState::Disconnected;
        RecoveryAction::CaptureSnapshotAndWait {
            backoff_ms: self.config.reconnect_base_backoff_ms,
        }
    }

    pub fn next_retry(&mut self) -> RecoveryAction {
        if self.current_attempt >= self.config.reconnect_max_retries {
            self.state = JackSessionState::Failed;
            return RecoveryAction::AbortRecovery {
                reason: "已达到最大重连尝试次数".to_string(),
            };
        }
        let attempt = self.current_attempt + 1;
        self.current_attempt = attempt;
        let backoff = compute_backoff_ms(
            self.config.reconnect_base_backoff_ms,
            self.config.reconnect_max_backoff_ms,
            attempt,
        );
        self.state = JackSessionState::Reconnecting {
            attempt,
            next_backoff_ms: backoff,
        };
        RecoveryAction::RetryReconnect {
            attempt,
            backoff_ms: backoff,
        }
    }

    pub fn on_server_restarted(
        &mut self,
        available_ports: &[JackPortDescriptor],
        rules: &[PhysicalPairRule],
    ) -> Result<JackReconnectReport, JackAutoconnectError> {
        let available_map = index_and_validate_ports(available_ports)?;
        let Some(snapshot) = self.last_snapshot.clone() else {
            let plan = jack_port_autoconnect_graph(&self.config, available_ports, rules, None)?;
            let restored_edges: Vec<JackConnectionEdge> = plan
                .connections
                .into_iter()
                .map(|c| JackConnectionEdge::new(c.source, c.target))
                .collect();
            self.state = JackSessionState::Restored;
            self.current_attempt = 0;
            return Ok(JackReconnectReport {
                restored_edges,
                remapped_by_alias: BTreeMap::new(),
                unresolved_edges: Vec::new(),
                missing_ports: Vec::new(),
                state: self.state.clone(),
                recovery_ratio_permille: 1000,
            });
        };

        let mut restored_edges = Vec::new();
        let mut remapped_by_alias = BTreeMap::new();
        let mut unresolved_edges = Vec::new();
        let mut missing_set = BTreeSet::new();
        let mut seen_edges = BTreeSet::new();

        for edge in &snapshot.connections {
            let resolved_source = resolve_snapshot_port(
                &edge.source,
                snapshot.ports.get(&edge.source),
                &available_map,
                &self.config.alias_match_priority,
            );
            let resolved_target = resolve_snapshot_port(
                &edge.target,
                snapshot.ports.get(&edge.target),
                &available_map,
                &self.config.alias_match_priority,
            );

            match (resolved_source, resolved_target) {
                (Some((src_name, _)), Some((dst_name, _))) => {
                    let candidate = JackConnectionEdge::new(src_name.clone(), dst_name.clone());
                    if validate_edge_against_ports(&candidate, &available_map).is_ok() {
                        if src_name != edge.source {
                            remapped_by_alias.insert(edge.source.clone(), src_name);
                        }
                        if dst_name != edge.target {
                            remapped_by_alias.insert(edge.target.clone(), dst_name);
                        }
                        if seen_edges.insert(candidate.clone()) {
                            restored_edges.push(candidate);
                        }
                    } else {
                        unresolved_edges.push(edge.clone());
                    }
                }
                (src_opt, dst_opt) => {
                    if src_opt.is_none() {
                        missing_set.insert(edge.source.clone());
                    }
                    if dst_opt.is_none() {
                        missing_set.insert(edge.target.clone());
                    }
                    unresolved_edges.push(edge.clone());
                }
            }
        }

        let total = snapshot.connections.len();
        let recovery_ratio_permille = if total == 0 {
            1000
        } else {
            ((restored_edges.len() as u64 * 1000) / (total as u64)) as u16
        };

        let missing_ports: Vec<String> = missing_set.into_iter().collect();
        self.state = if unresolved_edges.is_empty() {
            JackSessionState::Restored
        } else if !restored_edges.is_empty() {
            JackSessionState::Degraded
        } else {
            JackSessionState::Failed
        };
        self.current_attempt = 0;

        Ok(JackReconnectReport {
            restored_edges,
            remapped_by_alias,
            unresolved_edges,
            missing_ports,
            state: self.state.clone(),
            recovery_ratio_permille,
        })
    }
}

pub fn normalize_alias(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        }
    }
    out
}

pub fn parse_full_port_name(full_name: &str) -> Result<(&str, &str), JackAutoconnectError> {
    let Some((client, port)) = full_name.split_once(':') else {
        return Err(JackAutoconnectError::InvalidFullPortName(
            full_name.to_string(),
        ));
    };
    if client.trim().is_empty() || port.trim().is_empty() {
        return Err(JackAutoconnectError::InvalidFullPortName(
            full_name.to_string(),
        ));
    }
    Ok((client, port))
}

pub fn validate_connection_pair(
    source: &JackPortDescriptor,
    target: &JackPortDescriptor,
) -> Result<(), JackAutoconnectError> {
    let source_name = source.full_name();
    let target_name = target.full_name();
    if source_name == target_name {
        return Err(JackAutoconnectError::SelfConnectionForbidden(source_name));
    }
    if source.direction != JackPortDirection::Output || target.direction != JackPortDirection::Input
    {
        return Err(JackAutoconnectError::DirectionMismatch {
            source: source_name,
            target: target_name,
        });
    }
    if source.kind != target.kind {
        return Err(JackAutoconnectError::PortTypeMismatch {
            source: source_name,
            target: target_name,
        });
    }
    Ok(())
}

pub fn jack_port_autoconnect_graph(
    config: &AutoconnectConfig,
    available_ports: &[JackPortDescriptor],
    rules: &[PhysicalPairRule],
    saved_snapshot: Option<&JackTopologySnapshot>,
) -> Result<AutoconnectPlan, JackAutoconnectError> {
    config.validate()?;
    let port_map = index_and_validate_ports(available_ports)?;

    if config.mode == AutoConnectMode::Disabled {
        return Ok(AutoconnectPlan {
            connections: Vec::new(),
            skipped: Vec::new(),
            conflict_count: 0,
            fingerprint: compute_plan_fingerprint(&[]),
        });
    }

    let mut connections = Vec::new();
    let mut skipped = Vec::new();
    let mut used_edges = BTreeSet::new();
    let mut used_client_ports = BTreeSet::new();
    let mut conflict_count: usize = 0;

    if matches!(
        config.mode,
        AutoConnectMode::PreferSavedThenPhysical | AutoConnectMode::StrictSavedOnly
    ) && let Some(snapshot) = saved_snapshot
    {
        for edge in &snapshot.connections {
            let src_res = resolve_snapshot_port(
                &edge.source,
                snapshot.ports.get(&edge.source),
                &port_map,
                &config.alias_match_priority,
            );
            let dst_res = resolve_snapshot_port(
                &edge.target,
                snapshot.ports.get(&edge.target),
                &port_map,
                &config.alias_match_priority,
            );
            match (src_res, dst_res) {
                (Some((src_name, src_match)), Some((dst_name, dst_match))) => {
                    let candidate = JackConnectionEdge::new(src_name.clone(), dst_name.clone());
                    if validate_edge_against_ports(&candidate, &port_map).is_err() {
                        conflict_count += 1;
                        skipped.push(SkippedPort {
                            port: edge.source.clone(),
                            reason: "历史连接映射后的方向或类型不兼容".to_string(),
                        });
                        continue;
                    }
                    if connections.len() >= config.max_connections {
                        return Err(JackAutoconnectError::MaxConnectionsExceeded {
                            limit: config.max_connections,
                            requested: connections.len() + 1,
                        });
                    }
                    if used_edges.insert(candidate) {
                        let (match_source, matched_alias) =
                            merge_match_metadata(src_match, dst_match);
                        mark_client_port_used(
                            &config.client_name,
                            &src_name,
                            &dst_name,
                            &mut used_client_ports,
                        );
                        connections.push(PlannedConnection {
                            source: src_name,
                            target: dst_name,
                            match_source,
                            matched_alias,
                        });
                    }
                }
                _ => {
                    skipped.push(SkippedPort {
                        port: edge.source.clone(),
                        reason: "历史连接对应的源或目标端口当前不可用".to_string(),
                    });
                }
            }
        }
    }

    if config.mode != AutoConnectMode::StrictSavedOnly {
        let client_ports: Vec<&JackPortDescriptor> = port_map
            .values()
            .filter(|p| p.client_name == config.client_name)
            .collect();

        for client_port in client_ports {
            let client_full = client_port.full_name();
            if used_client_ports.contains(&client_full) {
                continue;
            }
            let matching_rule = rules.iter().find(|r| {
                r.direction == client_port.direction
                    && r.kind == client_port.kind
                    && port_matches_pattern(client_port, &r.client_port_pattern)
            });

            let target_dir = opposite_direction(client_port.direction);
            let mut candidates: Vec<&JackPortDescriptor> = port_map
                .values()
                .filter(|p| {
                    p.client_name != config.client_name
                        && p.direction == target_dir
                        && p.kind == client_port.kind
                        && (p.is_physical_port() || config.allow_non_physical_fallback)
                })
                .collect();

            candidates.sort_by_key(|p| {
                (
                    u8::from(!p.is_physical_port()),
                    p.channel_index.unwrap_or(u16::MAX),
                    p.full_name(),
                )
            });

            let mut matched: Option<(&JackPortDescriptor, MatchSource, Option<String>)> = None;

            if let Some(rule) = matching_rule {
                for alias in &rule.preferred_target_aliases {
                    if let Some(found) = find_port_by_alias(&candidates, alias) {
                        matched =
                            Some((found, MatchSource::RulePreferredAlias, Some(alias.clone())));
                        break;
                    }
                }
                if matched.is_none() && rule.fallback_to_physical_order {
                    matched = match_by_channel_order(client_port, &candidates);
                }
            } else {
                matched = match_by_channel_order(client_port, &candidates);
            }

            if let Some((peer, match_source, matched_alias)) = matched {
                let (src_name, dst_name) = match client_port.direction {
                    JackPortDirection::Output => (client_full.clone(), peer.full_name()),
                    JackPortDirection::Input => (peer.full_name(), client_full.clone()),
                };
                let edge = JackConnectionEdge::new(src_name.clone(), dst_name.clone());
                if connections.len() >= config.max_connections {
                    return Err(JackAutoconnectError::MaxConnectionsExceeded {
                        limit: config.max_connections,
                        requested: connections.len() + 1,
                    });
                }
                if used_edges.insert(edge) {
                    used_client_ports.insert(client_full);
                    connections.push(PlannedConnection {
                        source: src_name,
                        target: dst_name,
                        match_source,
                        matched_alias,
                    });
                }
            } else {
                skipped.push(SkippedPort {
                    port: client_full,
                    reason: "未找到方向与类型匹配的可用对端端口".to_string(),
                });
            }
        }
    }

    let fingerprint = compute_plan_fingerprint(&connections);
    Ok(AutoconnectPlan {
        connections,
        skipped,
        conflict_count,
        fingerprint,
    })
}

fn index_and_validate_ports(
    ports: &[JackPortDescriptor],
) -> Result<BTreeMap<String, JackPortDescriptor>, JackAutoconnectError> {
    let mut map = BTreeMap::new();
    for port in ports {
        port.validate()?;
        let full = port.full_name();
        if map.contains_key(&full) {
            return Err(JackAutoconnectError::DuplicatePort(full));
        }
        map.insert(full, port.clone());
    }
    Ok(map)
}

fn validate_edge_against_ports(
    edge: &JackConnectionEdge,
    ports: &BTreeMap<String, JackPortDescriptor>,
) -> Result<(), JackAutoconnectError> {
    let _ = parse_full_port_name(&edge.source)?;
    let _ = parse_full_port_name(&edge.target)?;
    let Some(source) = ports.get(&edge.source) else {
        return Err(JackAutoconnectError::PortNotFound(edge.source.clone()));
    };
    let Some(target) = ports.get(&edge.target) else {
        return Err(JackAutoconnectError::PortNotFound(edge.target.clone()));
    };
    validate_connection_pair(source, target)
}

fn opposite_direction(direction: JackPortDirection) -> JackPortDirection {
    match direction {
        JackPortDirection::Input => JackPortDirection::Output,
        JackPortDirection::Output => JackPortDirection::Input,
    }
}

fn port_matches_pattern(port: &JackPortDescriptor, pattern: &str) -> bool {
    let full = port.full_name();
    if pattern == "*" || pattern == full || pattern == port.port_name {
        return true;
    }
    if let Some(prefix) = pattern.strip_suffix('*') {
        return port.port_name.starts_with(prefix) || full.starts_with(prefix);
    }
    port.aliases.iter().any(|a| a == pattern)
}

fn find_port_by_alias<'a>(
    candidates: &[&'a JackPortDescriptor],
    alias: &str,
) -> Option<&'a JackPortDescriptor> {
    if let Some(found) = candidates
        .iter()
        .find(|p| p.full_name() == alias || p.aliases.iter().any(|a| a == alias))
    {
        return Some(*found);
    }
    let normalized = normalize_alias(alias);
    if normalized.is_empty() {
        return None;
    }
    candidates
        .iter()
        .find(|p| {
            normalize_alias(&p.full_name()) == normalized
                || p.aliases.iter().any(|a| normalize_alias(a) == normalized)
        })
        .copied()
}

fn match_by_channel_order<'a>(
    client_port: &JackPortDescriptor,
    candidates: &[&'a JackPortDescriptor],
) -> Option<(&'a JackPortDescriptor, MatchSource, Option<String>)> {
    if let Some(idx) = client_port.channel_index
        && let Some(found) = candidates
            .iter()
            .find(|p| p.is_physical_port() && p.channel_index == Some(idx))
    {
        return Some((*found, MatchSource::PhysicalChannelOrder, None));
    }
    candidates
        .iter()
        .find(|p| p.is_physical_port())
        .or_else(|| candidates.first())
        .map(|found| (*found, MatchSource::FallbackAnyMatching, None))
}

fn resolve_snapshot_port(
    full_name: &str,
    snapshot_desc: Option<&JackPortDescriptor>,
    available: &BTreeMap<String, JackPortDescriptor>,
    priority: &[AliasMatchMode],
) -> Option<(String, (MatchSource, Option<String>))> {
    let modes = if priority.is_empty() {
        &[
            AliasMatchMode::ExactFullName,
            AliasMatchMode::ExactAlias,
            AliasMatchMode::NormalizedAlias,
        ][..]
    } else {
        priority
    };

    for mode in modes {
        match mode {
            AliasMatchMode::ExactFullName => {
                if available.contains_key(full_name) {
                    return Some((full_name.to_string(), (MatchSource::SavedExact, None)));
                }
            }
            AliasMatchMode::ExactAlias => {
                if let Some(desc) = snapshot_desc {
                    for alias in &desc.aliases {
                        if let Some(found) = available.values().find(|p| {
                            p.direction == desc.direction
                                && p.kind == desc.kind
                                && p.aliases.iter().any(|a| a == alias)
                        }) {
                            return Some((
                                found.full_name(),
                                (MatchSource::SavedAlias, Some(alias.clone())),
                            ));
                        }
                    }
                }
            }
            AliasMatchMode::NormalizedAlias => {
                if let Some(desc) = snapshot_desc {
                    for alias in &desc.aliases {
                        let norm = normalize_alias(alias);
                        if norm.is_empty() {
                            continue;
                        }
                        if let Some(found) = available.values().find(|p| {
                            p.direction == desc.direction
                                && p.kind == desc.kind
                                && p.aliases.iter().any(|a| normalize_alias(a) == norm)
                        }) {
                            return Some((
                                found.full_name(),
                                (MatchSource::SavedNormalizedAlias, Some(alias.clone())),
                            ));
                        }
                    }
                }
            }
            AliasMatchMode::PrefixOrChannel => {
                if let Some(desc) = snapshot_desc
                    && let Some(idx) = desc.channel_index
                    && let Some(found) = available.values().find(|p| {
                        p.direction == desc.direction
                            && p.kind == desc.kind
                            && p.is_physical_port() == desc.is_physical_port()
                            && p.channel_index == Some(idx)
                    })
                {
                    return Some((found.full_name(), (MatchSource::PhysicalChannelOrder, None)));
                }
            }
        }
    }
    None
}

fn merge_match_metadata(
    src: (MatchSource, Option<String>),
    dst: (MatchSource, Option<String>),
) -> (MatchSource, Option<String>) {
    if src.0 >= dst.0 {
        (src.0, src.1.or(dst.1))
    } else {
        (dst.0, dst.1.or(src.1))
    }
}

fn mark_client_port_used(
    client_name: &str,
    src_name: &str,
    dst_name: &str,
    used: &mut BTreeSet<String>,
) {
    if src_name.starts_with(&format!("{client_name}:")) {
        used.insert(src_name.to_string());
    }
    if dst_name.starts_with(&format!("{client_name}:")) {
        used.insert(dst_name.to_string());
    }
}

fn compute_backoff_ms(base_ms: u64, max_ms: u64, attempt: u32) -> u64 {
    let shift = attempt.saturating_sub(1).min(16);
    let scaled = base_ms.saturating_mul(1u64 << shift);
    scaled.min(max_ms)
}

fn compute_plan_fingerprint(connections: &[PlannedConnection]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for conn in connections {
        hash = fnv1a_update_str(hash, &conn.source);
        hash = fnv1a_update_str(hash, &conn.target);
        hash = fnv1a_update_u8(hash, conn.match_source as u8);
        if let Some(alias) = &conn.matched_alias {
            hash = fnv1a_update_str(hash, alias);
        }
    }
    hash
}

fn fnv1a_update_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv1a_update_u8(hash, byte);
    }
    hash
}

fn fnv1a_update_str(mut hash: u64, text: &str) -> u64 {
    for byte in text.as_bytes() {
        hash = fnv1a_update_u8(hash, *byte);
    }
    fnv1a_update_u8(hash, 0xff)
}

#[cfg(test)]
mod tests;
