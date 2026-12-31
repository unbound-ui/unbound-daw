use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BUS_MATRIX_SCHEMA_VERSION_V1: u32 = 1;
pub const MIN_SEND_GAIN_DB: f64 = -96.0;
pub const MAX_SEND_GAIN_DB: f64 = 24.0;
pub const MIN_PAN: f64 = -1.0;
pub const MAX_PAN: f64 = 1.0;
pub const MAX_CHANNELS: u16 = 64;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BusNodeId(u64);

impl BusNodeId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for BusNodeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoutingEdgeId(u64);

impl RoutingEdgeId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for RoutingEdgeId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BusKind {
    Track,
    SubGroup,
    AuxFx,
    Sidechain,
    Master,
}

impl BusKind {
    pub const ALL: [Self; 5] = [
        Self::Track,
        Self::SubGroup,
        Self::AuxFx,
        Self::Sidechain,
        Self::Master,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Track => "轨道",
            Self::SubGroup => "编组总线",
            Self::AuxFx => "效果辅助总线",
            Self::Sidechain => "侧链总线",
            Self::Master => "主输出总线",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RoutingTapPoint {
    PreFader,
    #[default]
    PostFader,
    PostFx,
}

impl RoutingTapPoint {
    pub const ALL: [Self; 3] = [Self::PreFader, Self::PostFader, Self::PostFx];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PreFader => "推子前",
            Self::PostFader => "推子后",
            Self::PostFx => "效果器后",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusNode {
    pub id: BusNodeId,
    pub name: String,
    pub kind: BusKind,
    pub channels: u16,
    pub latency_samples: u32,
    pub muted: bool,
    pub solo: bool,
    pub solo_safe: bool,
}

impl BusNode {
    pub fn validate(&self) -> Result<(), BusMatrixError> {
        if self.name.trim().is_empty() {
            return Err(BusMatrixError::EmptyNodeName);
        }
        if !(1..=MAX_CHANNELS).contains(&self.channels) {
            return Err(BusMatrixError::InvalidChannelCount {
                node: self.id,
                channels: self.channels,
            });
        }
        Ok(())
    }

    pub fn display_label_zh(&self) -> String {
        format!("{}({})", self.name.trim(), self.id.get())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoutingEdge {
    pub id: RoutingEdgeId,
    pub source: BusNodeId,
    pub target: BusNodeId,
    pub gain_db: f64,
    pub pan: f64,
    pub tap_point: RoutingTapPoint,
    pub phase_invert: bool,
    pub enabled: bool,
}

impl RoutingEdge {
    pub fn validate(&self) -> Result<(), BusMatrixError> {
        validate_gain_db(self.gain_db)?;
        validate_pan(self.pan)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatrixSnapshot {
    pub schema_version: u32,
    pub nodes: BTreeMap<BusNodeId, BusNode>,
    pub edges: BTreeMap<RoutingEdgeId, RoutingEdge>,
    pub next_edge_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub order: Vec<BusNodeId>,
    pub layers: Vec<Vec<BusNodeId>>,
    pub cumulative_latency_samples: BTreeMap<BusNodeId, u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BusMatrixError {
    #[error("总线节点名称不能为空")]
    EmptyNodeName,
    #[error("节点 {node} 的通道数 {channels} 无效，必须位于 1 至 64 之间")]
    InvalidChannelCount { node: BusNodeId, channels: u16 },
    #[error("总线节点 {node} 已存在，不能重复添加")]
    DuplicateNode { node: BusNodeId },
    #[error("未找到总线节点 {node}")]
    NodeNotFound { node: BusNodeId },
    #[error("未找到路由连接 {edge}")]
    EdgeNotFound { edge: RoutingEdgeId },
    #[error("节点 {source_node} 到 {target} 在“{tap_point}”抽头位置已存在路由连接")]
    DuplicateEdge {
        source_node: BusNodeId,
        target: BusNodeId,
        tap_point: &'static str,
    },
    #[error("检测到直接反馈自环：节点 {node} 不能路由到自身")]
    SelfLoop { node: BusNodeId },
    #[error("检测到多跳反馈环路，已拦截闭环路由：{summary}")]
    FeedbackCycleDetected {
        path: Vec<BusNodeId>,
        summary: String,
    },
    #[error("主输出总线 {node} 不能作为路由源发送到其他节点")]
    MasterCannotRouteOut { node: BusNodeId },
    #[error("发送增益无效：{detail}")]
    InvalidGainDb { detail: String },
    #[error("声像位置无效：{detail}")]
    InvalidPan { detail: String },
    #[error("路由连接编号已达上限，无法继续分配")]
    EdgeIdOverflow,
    #[error("路由矩阵快照版本不匹配：当前为 {found}，要求为 {required_version}")]
    SchemaVersionMismatch { found: u32, required_version: u32 },
    #[error("路由矩阵序列化失败：{detail}")]
    SerializationFailed { detail: String },
    #[error("路由矩阵反序列化失败：{detail}")]
    DeserializationFailed { detail: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BusMatrixRoutingGraph {
    nodes: BTreeMap<BusNodeId, BusNode>,
    edges: BTreeMap<RoutingEdgeId, RoutingEdge>,
    next_edge_id: u64,
}

impl Default for BusMatrixRoutingGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl BusMatrixRoutingGraph {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            next_edge_id: 1,
        }
    }

    pub fn add_node(&mut self, node: BusNode) -> Result<(), BusMatrixError> {
        node.validate()?;
        if self.nodes.contains_key(&node.id) {
            return Err(BusMatrixError::DuplicateNode { node: node.id });
        }
        self.nodes.insert(node.id, node);
        Ok(())
    }

    pub fn remove_node(&mut self, id: BusNodeId) -> Result<BusNode, BusMatrixError> {
        let removed = self
            .nodes
            .remove(&id)
            .ok_or(BusMatrixError::NodeNotFound { node: id })?;
        self.edges
            .retain(|_, edge| edge.source != id && edge.target != id);
        Ok(removed)
    }

    pub fn node(&self, id: BusNodeId) -> Option<&BusNode> {
        self.nodes.get(&id)
    }

    pub fn nodes(&self) -> &BTreeMap<BusNodeId, BusNode> {
        &self.nodes
    }

    pub fn edge(&self, id: RoutingEdgeId) -> Option<&RoutingEdge> {
        self.edges.get(&id)
    }

    pub fn edges(&self) -> &BTreeMap<RoutingEdgeId, RoutingEdge> {
        &self.edges
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_edge(
        &mut self,
        source: BusNodeId,
        target: BusNodeId,
        gain_db: f64,
        pan: f64,
        tap_point: RoutingTapPoint,
        phase_invert: bool,
        enabled: bool,
    ) -> Result<RoutingEdgeId, BusMatrixError> {
        let source_node = self
            .nodes
            .get(&source)
            .ok_or(BusMatrixError::NodeNotFound { node: source })?;
        if !self.nodes.contains_key(&target) {
            return Err(BusMatrixError::NodeNotFound { node: target });
        }
        if source_node.kind == BusKind::Master {
            return Err(BusMatrixError::MasterCannotRouteOut { node: source });
        }
        if source == target {
            return Err(BusMatrixError::SelfLoop { node: source });
        }
        validate_gain_db(gain_db)?;
        validate_pan(pan)?;
        if self.has_duplicate_edge(source, target, tap_point) {
            return Err(BusMatrixError::DuplicateEdge {
                source_node: source,
                target,
                tap_point: tap_point.label_zh(),
            });
        }
        if enabled && let Some(cycle_path) = self.find_enabled_path(target, source) {
            let mut full_path = Vec::with_capacity(cycle_path.len() + 1);
            full_path.push(source);
            full_path.extend(cycle_path);
            let summary = self.format_cycle_summary(&full_path);
            return Err(BusMatrixError::FeedbackCycleDetected {
                path: full_path,
                summary,
            });
        }
        let id = RoutingEdgeId::new(self.next_edge_id);
        let next_id = self
            .next_edge_id
            .checked_add(1)
            .ok_or(BusMatrixError::EdgeIdOverflow)?;
        let edge = RoutingEdge {
            id,
            source,
            target,
            gain_db: normalize_zero(gain_db),
            pan: normalize_zero(pan),
            tap_point,
            phase_invert,
            enabled,
        };
        self.edges.insert(id, edge);
        self.next_edge_id = next_id;
        Ok(id)
    }

    pub fn remove_edge(&mut self, id: RoutingEdgeId) -> Result<RoutingEdge, BusMatrixError> {
        self.edges
            .remove(&id)
            .ok_or(BusMatrixError::EdgeNotFound { edge: id })
    }

    pub fn set_edge_enabled(
        &mut self,
        id: RoutingEdgeId,
        enabled: bool,
    ) -> Result<(), BusMatrixError> {
        let (source, target, already_enabled) = match self.edges.get(&id) {
            Some(edge) => (edge.source, edge.target, edge.enabled),
            None => return Err(BusMatrixError::EdgeNotFound { edge: id }),
        };
        if enabled
            && !already_enabled
            && let Some(cycle_path) = self.find_enabled_path(target, source)
        {
            let mut full_path = Vec::with_capacity(cycle_path.len() + 1);
            full_path.push(source);
            full_path.extend(cycle_path);
            let summary = self.format_cycle_summary(&full_path);
            return Err(BusMatrixError::FeedbackCycleDetected {
                path: full_path,
                summary,
            });
        }
        if let Some(edge) = self.edges.get_mut(&id) {
            edge.enabled = enabled;
        }
        Ok(())
    }

    pub fn set_edge_gain_db(
        &mut self,
        id: RoutingEdgeId,
        gain_db: f64,
    ) -> Result<(), BusMatrixError> {
        validate_gain_db(gain_db)?;
        let edge = self
            .edges
            .get_mut(&id)
            .ok_or(BusMatrixError::EdgeNotFound { edge: id })?;
        edge.gain_db = normalize_zero(gain_db);
        Ok(())
    }

    pub fn set_edge_pan(&mut self, id: RoutingEdgeId, pan: f64) -> Result<(), BusMatrixError> {
        validate_pan(pan)?;
        let edge = self
            .edges
            .get_mut(&id)
            .ok_or(BusMatrixError::EdgeNotFound { edge: id })?;
        edge.pan = normalize_zero(pan);
        Ok(())
    }

    pub fn incoming_edges(&self, target: BusNodeId) -> Vec<&RoutingEdge> {
        self.edges
            .values()
            .filter(|edge| edge.target == target)
            .collect()
    }

    pub fn outgoing_edges(&self, source: BusNodeId) -> Vec<&RoutingEdge> {
        self.edges
            .values()
            .filter(|edge| edge.source == source)
            .collect()
    }

    pub fn topological_sort(&self) -> Result<Vec<BusNodeId>, BusMatrixError> {
        Ok(self.build_execution_plan()?.order)
    }

    pub fn build_execution_plan(&self) -> Result<ExecutionPlan, BusMatrixError> {
        let mut indegree: BTreeMap<BusNodeId, usize> = BTreeMap::new();
        let mut adjacency: BTreeMap<BusNodeId, Vec<BusNodeId>> = BTreeMap::new();
        let mut cumulative_latency_samples: BTreeMap<BusNodeId, u32> = BTreeMap::new();

        for (id, node) in &self.nodes {
            indegree.insert(*id, 0);
            adjacency.insert(*id, Vec::new());
            cumulative_latency_samples.insert(*id, node.latency_samples);
        }

        for edge in self.edges.values() {
            if !edge.enabled {
                continue;
            }
            if !self.nodes.contains_key(&edge.source) {
                return Err(BusMatrixError::NodeNotFound { node: edge.source });
            }
            if !self.nodes.contains_key(&edge.target) {
                return Err(BusMatrixError::NodeNotFound { node: edge.target });
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.source) {
                neighbors.push(edge.target);
            }
            if let Some(deg) = indegree.get_mut(&edge.target) {
                *deg += 1;
            }
        }

        for neighbors in adjacency.values_mut() {
            neighbors.sort();
        }

        let mut ready: BTreeSet<BusNodeId> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(*id) } else { None })
            .collect();

        let mut order: Vec<BusNodeId> = Vec::with_capacity(self.nodes.len());
        let mut layers: Vec<Vec<BusNodeId>> = Vec::new();

        while !ready.is_empty() {
            let current_layer: Vec<BusNodeId> = ready.iter().copied().collect();
            ready.clear();

            for node_id in &current_layer {
                order.push(*node_id);
                let mut src_latency = 0;
                if let Some(value) = cumulative_latency_samples.get(node_id).copied() {
                    src_latency = value;
                }
                if let Some(neighbors) = adjacency.get(node_id) {
                    for next_id in neighbors {
                        let own_latency = match self.nodes.get(next_id) {
                            Some(node) => node.latency_samples,
                            None => 0,
                        };
                        let candidate = src_latency.saturating_add(own_latency);
                        if let Some(entry) = cumulative_latency_samples.get_mut(next_id)
                            && candidate > *entry
                        {
                            *entry = candidate;
                        }
                        if let Some(deg) = indegree.get_mut(next_id) {
                            *deg = deg.saturating_sub(1);
                            if *deg == 0 {
                                ready.insert(*next_id);
                            }
                        }
                    }
                }
            }

            layers.push(current_layer);
        }

        if order.len() < self.nodes.len() {
            let cycle_path = self.detect_any_enabled_cycle();
            let summary = self.format_cycle_summary(&cycle_path);
            return Err(BusMatrixError::FeedbackCycleDetected {
                path: cycle_path,
                summary,
            });
        }

        Ok(ExecutionPlan {
            order,
            layers,
            cumulative_latency_samples,
        })
    }

    pub fn validate_matrix(&self) -> Result<(), BusMatrixError> {
        for node in self.nodes.values() {
            node.validate()?;
        }

        let mut seen_keys: BTreeSet<(BusNodeId, BusNodeId, RoutingTapPoint)> = BTreeSet::new();
        for edge in self.edges.values() {
            edge.validate()?;
            let source_node = self
                .nodes
                .get(&edge.source)
                .ok_or(BusMatrixError::NodeNotFound { node: edge.source })?;
            if !self.nodes.contains_key(&edge.target) {
                return Err(BusMatrixError::NodeNotFound { node: edge.target });
            }
            if source_node.kind == BusKind::Master {
                return Err(BusMatrixError::MasterCannotRouteOut { node: edge.source });
            }
            if edge.source == edge.target {
                return Err(BusMatrixError::SelfLoop { node: edge.source });
            }
            if !seen_keys.insert((edge.source, edge.target, edge.tap_point)) {
                return Err(BusMatrixError::DuplicateEdge {
                    source_node: edge.source,
                    target: edge.target,
                    tap_point: edge.tap_point.label_zh(),
                });
            }
        }

        self.build_execution_plan()?;
        Ok(())
    }

    pub fn to_snapshot(&self) -> MatrixSnapshot {
        let mut normalized_edges = BTreeMap::new();
        for (id, edge) in &self.edges {
            let mut copy = edge.clone();
            copy.gain_db = normalize_zero(copy.gain_db);
            copy.pan = normalize_zero(copy.pan);
            normalized_edges.insert(*id, copy);
        }
        MatrixSnapshot {
            schema_version: BUS_MATRIX_SCHEMA_VERSION_V1,
            nodes: self.nodes.clone(),
            edges: normalized_edges,
            next_edge_id: self.next_edge_id,
        }
    }

    pub fn from_snapshot(snapshot: MatrixSnapshot) -> Result<Self, BusMatrixError> {
        if snapshot.schema_version != BUS_MATRIX_SCHEMA_VERSION_V1 {
            return Err(BusMatrixError::SchemaVersionMismatch {
                found: snapshot.schema_version,
                required_version: BUS_MATRIX_SCHEMA_VERSION_V1,
            });
        }
        let mut max_edge_id = 0;
        if let Some(value) = snapshot.edges.keys().map(|id| id.get()).max() {
            max_edge_id = value;
        }
        let next_edge_id = if snapshot.next_edge_id <= max_edge_id {
            max_edge_id
                .checked_add(1)
                .ok_or(BusMatrixError::EdgeIdOverflow)?
        } else {
            snapshot.next_edge_id
        };
        let mut graph = Self {
            nodes: snapshot.nodes,
            edges: snapshot.edges,
            next_edge_id,
        };
        for edge in graph.edges.values_mut() {
            edge.gain_db = normalize_zero(edge.gain_db);
            edge.pan = normalize_zero(edge.pan);
        }
        graph.validate_matrix()?;
        Ok(graph)
    }

    pub fn to_json_string(&self) -> Result<String, BusMatrixError> {
        let snapshot = self.to_snapshot();
        serde_json::to_string(&snapshot).map_err(|err| BusMatrixError::SerializationFailed {
            detail: err.to_string(),
        })
    }

    pub fn to_json_pretty(&self) -> Result<String, BusMatrixError> {
        let snapshot = self.to_snapshot();
        serde_json::to_string_pretty(&snapshot).map_err(|err| BusMatrixError::SerializationFailed {
            detail: err.to_string(),
        })
    }

    pub fn from_json_str(json: &str) -> Result<Self, BusMatrixError> {
        let snapshot: MatrixSnapshot =
            serde_json::from_str(json).map_err(|err| BusMatrixError::DeserializationFailed {
                detail: err.to_string(),
            })?;
        Self::from_snapshot(snapshot)
    }

    pub fn deterministic_checksum_fnv1a64(&self) -> Result<u64, BusMatrixError> {
        let json = self.to_json_string()?;
        Ok(fnv1a_64(json.as_bytes()))
    }

    fn has_duplicate_edge(
        &self,
        source: BusNodeId,
        target: BusNodeId,
        tap_point: RoutingTapPoint,
    ) -> bool {
        self.edges.values().any(|edge| {
            edge.source == source && edge.target == target && edge.tap_point == tap_point
        })
    }

    fn find_enabled_path(&self, start: BusNodeId, goal: BusNodeId) -> Option<Vec<BusNodeId>> {
        let adjacency = self.build_enabled_adjacency();
        let mut visited: BTreeSet<BusNodeId> = BTreeSet::new();
        let mut stack: Vec<BusNodeId> = Vec::new();
        if dfs_find_path(start, goal, &adjacency, &mut visited, &mut stack) {
            Some(stack)
        } else {
            None
        }
    }

    fn build_enabled_adjacency(&self) -> BTreeMap<BusNodeId, Vec<BusNodeId>> {
        let mut adjacency: BTreeMap<BusNodeId, Vec<BusNodeId>> = BTreeMap::new();
        for id in self.nodes.keys() {
            adjacency.insert(*id, Vec::new());
        }
        for edge in self.edges.values() {
            if !edge.enabled {
                continue;
            }
            if let Some(neighbors) = adjacency.get_mut(&edge.source) {
                neighbors.push(edge.target);
            }
        }
        for neighbors in adjacency.values_mut() {
            neighbors.sort();
            neighbors.dedup();
        }
        adjacency
    }

    fn detect_any_enabled_cycle(&self) -> Vec<BusNodeId> {
        let adjacency = self.build_enabled_adjacency();
        let mut state: BTreeMap<BusNodeId, u8> = BTreeMap::new();
        let mut stack: Vec<BusNodeId> = Vec::new();
        for start in self.nodes.keys() {
            if state.get(start).copied() == Some(2) {
                continue;
            }
            if let Some(cycle) = dfs_find_cycle(*start, &adjacency, &mut state, &mut stack) {
                return cycle;
            }
        }
        Vec::new()
    }

    fn format_cycle_summary(&self, path: &[BusNodeId]) -> String {
        path.iter()
            .map(|id| match self.nodes.get(id) {
                Some(node) => node.display_label_zh(),
                None => format!("未知节点({})", id.get()),
            })
            .collect::<Vec<String>>()
            .join(" → ")
    }
}

fn dfs_find_path(
    current: BusNodeId,
    goal: BusNodeId,
    adjacency: &BTreeMap<BusNodeId, Vec<BusNodeId>>,
    visited: &mut BTreeSet<BusNodeId>,
    stack: &mut Vec<BusNodeId>,
) -> bool {
    if !visited.insert(current) {
        return false;
    }
    stack.push(current);
    if current == goal {
        return true;
    }
    if let Some(neighbors) = adjacency.get(&current) {
        for next_id in neighbors {
            if dfs_find_path(*next_id, goal, adjacency, visited, stack) {
                return true;
            }
        }
    }
    stack.pop();
    false
}

fn dfs_find_cycle(
    current: BusNodeId,
    adjacency: &BTreeMap<BusNodeId, Vec<BusNodeId>>,
    state: &mut BTreeMap<BusNodeId, u8>,
    stack: &mut Vec<BusNodeId>,
) -> Option<Vec<BusNodeId>> {
    state.insert(current, 1);
    stack.push(current);

    if let Some(neighbors) = adjacency.get(&current) {
        for next_id in neighbors {
            match state.get(next_id).copied() {
                Some(1) => {
                    if let Some(pos) = stack.iter().position(|id| id == next_id) {
                        let mut cycle = stack[pos..].to_vec();
                        cycle.push(*next_id);
                        return Some(cycle);
                    }
                }
                Some(2) => {}
                _ => {
                    if let Some(cycle) = dfs_find_cycle(*next_id, adjacency, state, stack) {
                        return Some(cycle);
                    }
                }
            }
        }
    }

    stack.pop();
    state.insert(current, 2);
    None
}

fn validate_gain_db(gain_db: f64) -> Result<(), BusMatrixError> {
    if !gain_db.is_finite() || !(MIN_SEND_GAIN_DB..=MAX_SEND_GAIN_DB).contains(&gain_db) {
        return Err(BusMatrixError::InvalidGainDb {
            detail: format!(
                "增益 {:.2} dB 超出有效范围（{:.0} 至 +{:.0} dB）",
                gain_db, MIN_SEND_GAIN_DB, MAX_SEND_GAIN_DB
            ),
        });
    }
    Ok(())
}

fn validate_pan(pan: f64) -> Result<(), BusMatrixError> {
    if !pan.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&pan) {
        return Err(BusMatrixError::InvalidPan {
            detail: format!(
                "声像值 {:.2} 超出有效范围（{:.1} 至 +{:.1}）",
                pan, MIN_PAN, MAX_PAN
            ),
        });
    }
    Ok(())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let mut hash = OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    hash
}
