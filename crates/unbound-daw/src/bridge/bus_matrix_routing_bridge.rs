use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::bus_matrix_routing_model::{
    BusKind, BusMatrixError, BusMatrixRoutingGraph, BusNode, BusNodeId, ExecutionPlan,
    MatrixSnapshot, RoutingEdgeId, RoutingTapPoint, fnv1a_64,
};
use unbound_daw_core::model::{BusKind as ModelBusKind, SendTap as ModelSendTap};

pub const DEFAULT_MAX_HISTORY_DEPTH: usize = 64;
pub const MIN_HISTORY_DEPTH: usize = 1;
pub const MAX_HISTORY_DEPTH: usize = 512;

#[must_use]
pub const fn map_model_bus_kind_to_matrix(kind: ModelBusKind) -> BusKind {
    match kind {
        ModelBusKind::Group => BusKind::SubGroup,
        ModelBusKind::Return => BusKind::AuxFx,
    }
}

#[must_use]
pub const fn map_matrix_bus_kind_to_model(kind: BusKind) -> Option<ModelBusKind> {
    match kind {
        BusKind::SubGroup => Some(ModelBusKind::Group),
        BusKind::AuxFx => Some(ModelBusKind::Return),
        BusKind::Track | BusKind::Sidechain | BusKind::Master => None,
    }
}

#[must_use]
pub const fn map_model_send_tap_to_matrix(tap: ModelSendTap) -> RoutingTapPoint {
    match tap {
        ModelSendTap::PreFader => RoutingTapPoint::PreFader,
        ModelSendTap::PostFader => RoutingTapPoint::PostFader,
    }
}

#[must_use]
pub const fn map_matrix_tap_to_model_send_tap(tap: RoutingTapPoint) -> Option<ModelSendTap> {
    match tap {
        RoutingTapPoint::PreFader => Some(ModelSendTap::PreFader),
        RoutingTapPoint::PostFader => Some(ModelSendTap::PostFader),
        RoutingTapPoint::PostFx => None,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BusMatrixBridgeError {
    #[error("{0}")]
    Core(#[from] BusMatrixError),
    #[error("撤销历史深度 {depth} 无效，必须位于 {min} 至 {max} 之间")]
    InvalidHistoryDepth {
        depth: usize,
        min: usize,
        max: usize,
    },
    #[error("没有可撤销的路由矩阵操作")]
    NothingToUndo,
    #[error("没有可重做的路由矩阵操作")]
    NothingToRedo,
    #[error("当前已有进行中的路由事务，请先提交或回滚")]
    TransactionAlreadyActive,
    #[error("当前没有进行中的路由事务")]
    NoActiveTransaction,
    #[error("路由矩阵快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error(
        "无法切换路由连接 {edge} 的抽头点：节点 {source_node} 到 {target} 在“{tap_point}”抽头位置已存在连接"
    )]
    DuplicateTapTarget {
        edge: RoutingEdgeId,
        source_node: BusNodeId,
        target: BusNodeId,
        tap_point: &'static str,
    },
    #[error("路由矩阵状态序列化失败：{detail}")]
    SerializationFailed { detail: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub label_zh: String,
    pub snapshot: MatrixSnapshot,
    pub checksum_fnv1a64: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
struct TransactionState {
    label_zh: String,
    baseline_snapshot: MatrixSnapshot,
    baseline_checksum_fnv1a64: u64,
    baseline_revision: u64,
    mutation_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BusMatrixBridgeCommand {
    AddNode(BusNode),
    RemoveNode(BusNodeId),
    UpdateNodeState {
        id: BusNodeId,
        muted: Option<bool>,
        solo: Option<bool>,
        solo_safe: Option<bool>,
        latency_samples: Option<u32>,
        name: Option<String>,
        channels: Option<u16>,
    },
    AddEdge {
        source: BusNodeId,
        target: BusNodeId,
        gain_db: f64,
        pan: f64,
        tap_point: RoutingTapPoint,
        phase_invert: bool,
        enabled: bool,
    },
    RemoveEdge(RoutingEdgeId),
    SetEdgeEnabled {
        id: RoutingEdgeId,
        enabled: bool,
    },
    SetEdgeGainDb {
        id: RoutingEdgeId,
        gain_db: f64,
    },
    SetEdgePan {
        id: RoutingEdgeId,
        pan: f64,
    },
    SetEdgeTapPoint {
        id: RoutingEdgeId,
        tap_point: RoutingTapPoint,
    },
    SetEdgePhaseInvert {
        id: RoutingEdgeId,
        phase_invert: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusMatrixCommandResult {
    pub revision: u64,
    pub checksum_fnv1a64: u64,
    pub created_edge_id: Option<RoutingEdgeId>,
    pub status_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusMatrixBridgeSummary {
    pub node_count: usize,
    pub edge_count: usize,
    pub enabled_edge_count: usize,
    pub layer_count: usize,
    pub max_cumulative_latency_samples: u32,
    pub revision: u64,
    pub checksum_fnv1a64: u64,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub in_transaction: bool,
    pub status_zh: String,
}

#[derive(Debug, Clone)]
pub struct BusMatrixRoutingBridge {
    graph: BusMatrixRoutingGraph,
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_history_depth: usize,
    revision: u64,
    active_tx: Option<TransactionState>,
    last_status_zh: String,
}

impl Default for BusMatrixRoutingBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl BusMatrixRoutingBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            graph: BusMatrixRoutingGraph::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth: DEFAULT_MAX_HISTORY_DEPTH,
            revision: 0,
            active_tx: None,
            last_status_zh: String::from("总线路由矩阵已就绪"),
        }
    }

    pub fn with_max_history(max_history_depth: usize) -> Result<Self, BusMatrixBridgeError> {
        validate_history_depth(max_history_depth)?;
        Ok(Self {
            max_history_depth,
            ..Self::new()
        })
    }

    pub fn from_graph(
        graph: BusMatrixRoutingGraph,
        max_history_depth: usize,
    ) -> Result<Self, BusMatrixBridgeError> {
        validate_history_depth(max_history_depth)?;
        graph.validate_matrix()?;
        let status = format!(
            "已加载总线路由矩阵：{} 个节点，{} 条连接",
            graph.nodes().len(),
            graph.edges().len()
        );
        Ok(Self {
            graph,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history_depth,
            revision: 0,
            active_tx: None,
            last_status_zh: status,
        })
    }

    #[must_use]
    pub fn graph(&self) -> &BusMatrixRoutingGraph {
        &self.graph
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.active_tx.is_none() && !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        self.active_tx.is_none() && !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    #[must_use]
    pub fn in_transaction(&self) -> bool {
        self.active_tx.is_some()
    }

    #[must_use]
    pub fn max_history_depth(&self) -> usize {
        self.max_history_depth
    }

    #[must_use]
    pub fn last_status_zh(&self) -> &str {
        &self.last_status_zh
    }

    pub fn checksum_fnv1a64(&self) -> Result<u64, BusMatrixBridgeError> {
        Ok(self.graph.deterministic_checksum_fnv1a64()?)
    }

    #[must_use]
    pub fn snapshot(&self) -> MatrixSnapshot {
        self.graph.to_snapshot()
    }

    pub fn snapshot_with_checksum(&self) -> Result<(MatrixSnapshot, u64), BusMatrixBridgeError> {
        let snapshot = self.graph.to_snapshot();
        let checksum = snapshot_checksum_fnv1a64(&snapshot)?;
        Ok((snapshot, checksum))
    }

    pub fn execution_plan(&self) -> Result<ExecutionPlan, BusMatrixBridgeError> {
        Ok(self.graph.build_execution_plan()?)
    }

    #[must_use]
    pub fn nodes_by_kind(&self, kind: BusKind) -> Vec<&BusNode> {
        self.graph
            .nodes()
            .values()
            .filter(|node| node.kind == kind)
            .collect()
    }

    pub fn node_counts_by_kind(&self) -> BTreeMap<BusKind, usize> {
        let mut counts = BTreeMap::new();
        for kind in BusKind::ALL {
            counts.insert(kind, 0);
        }
        for node in self.graph.nodes().values() {
            if let Some(entry) = counts.get_mut(&node.kind) {
                *entry += 1;
            }
        }
        counts
    }

    pub fn to_json_string(&self) -> Result<String, BusMatrixBridgeError> {
        Ok(self.graph.to_json_string()?)
    }

    pub fn to_json_pretty(&self) -> Result<String, BusMatrixBridgeError> {
        Ok(self.graph.to_json_pretty()?)
    }

    pub fn summary(&self) -> Result<BusMatrixBridgeSummary, BusMatrixBridgeError> {
        let plan = self.graph.build_execution_plan()?;
        let checksum = self.graph.deterministic_checksum_fnv1a64()?;
        let enabled_edge_count = self
            .graph
            .edges()
            .values()
            .filter(|edge| edge.enabled)
            .count();
        let mut max_cumulative_latency_samples = 0;
        for latency in plan.cumulative_latency_samples.values().copied() {
            if latency > max_cumulative_latency_samples {
                max_cumulative_latency_samples = latency;
            }
        }
        let status_zh = if self.active_tx.is_some() {
            format!(
                "事务进行中：{} 节点 / {} 启用连接 / 修订 #{}",
                self.graph.nodes().len(),
                enabled_edge_count,
                self.revision
            )
        } else {
            format!(
                "就绪：{} 节点 / {} 启用连接 / 最大延迟 {} 采样 / 修订 #{}",
                self.graph.nodes().len(),
                enabled_edge_count,
                max_cumulative_latency_samples,
                self.revision
            )
        };
        Ok(BusMatrixBridgeSummary {
            node_count: self.graph.nodes().len(),
            edge_count: self.graph.edges().len(),
            enabled_edge_count,
            layer_count: plan.layers.len(),
            max_cumulative_latency_samples,
            revision: self.revision,
            checksum_fnv1a64: checksum,
            undo_depth: self.undo_stack.len(),
            redo_depth: self.redo_stack.len(),
            in_transaction: self.active_tx.is_some(),
            status_zh,
        })
    }

    pub fn begin_transaction(
        &mut self,
        label_zh: impl Into<String>,
    ) -> Result<(), BusMatrixBridgeError> {
        if self.active_tx.is_some() {
            return Err(BusMatrixBridgeError::TransactionAlreadyActive);
        }
        let (baseline_snapshot, baseline_checksum_fnv1a64) = self.snapshot_with_checksum()?;
        let raw_label = label_zh.into();
        let label = if raw_label.trim().is_empty() {
            String::from("批量路由调整")
        } else {
            raw_label.trim().to_string()
        };
        self.last_status_zh = format!("已开启路由事务：{label}");
        self.active_tx = Some(TransactionState {
            label_zh: label,
            baseline_snapshot,
            baseline_checksum_fnv1a64,
            baseline_revision: self.revision,
            mutation_count: 0,
        });
        Ok(())
    }

    pub fn commit_transaction(&mut self) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        let tx = match self.active_tx.take() {
            Some(tx) => tx,
            None => return Err(BusMatrixBridgeError::NoActiveTransaction),
        };
        if let Err(err) = self.graph.validate_matrix() {
            self.active_tx = Some(tx);
            return Err(err.into());
        }
        let checksum = self.graph.deterministic_checksum_fnv1a64()?;
        if tx.mutation_count > 0 && checksum != tx.baseline_checksum_fnv1a64 {
            self.push_undo_entry(HistoryEntry {
                label_zh: tx.label_zh.clone(),
                snapshot: tx.baseline_snapshot,
                checksum_fnv1a64: tx.baseline_checksum_fnv1a64,
                revision: tx.baseline_revision,
            });
            self.redo_stack.clear();
            self.revision = self.revision.saturating_add(1);
            let status = format!(
                "已提交路由事务：{}（{} 项变更）",
                tx.label_zh, tx.mutation_count
            );
            self.last_status_zh = status.clone();
            Ok(BusMatrixCommandResult {
                revision: self.revision,
                checksum_fnv1a64: checksum,
                created_edge_id: None,
                status_zh: status,
            })
        } else {
            let status = format!("已结束空路由事务：{}", tx.label_zh);
            self.last_status_zh = status.clone();
            Ok(BusMatrixCommandResult {
                revision: self.revision,
                checksum_fnv1a64: checksum,
                created_edge_id: None,
                status_zh: status,
            })
        }
    }

    pub fn rollback_transaction(&mut self) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        let tx = match self.active_tx.take() {
            Some(tx) => tx,
            None => return Err(BusMatrixBridgeError::NoActiveTransaction),
        };
        let restored = BusMatrixRoutingGraph::from_snapshot(tx.baseline_snapshot)?;
        let checksum = restored.deterministic_checksum_fnv1a64()?;
        if checksum != tx.baseline_checksum_fnv1a64 {
            return Err(BusMatrixBridgeError::ChecksumMismatch {
                expected: tx.baseline_checksum_fnv1a64,
                actual: checksum,
            });
        }
        self.graph = restored;
        self.revision = tx.baseline_revision;
        let status = format!("已回滚路由事务：{}", tx.label_zh);
        self.last_status_zh = status.clone();
        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: checksum,
            created_edge_id: None,
            status_zh: status,
        })
    }

    pub fn apply_command(
        &mut self,
        command: BusMatrixBridgeCommand,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        let mut candidate = self.graph.clone();
        let (label_zh, created_edge_id) = match command {
            BusMatrixBridgeCommand::AddNode(node) => {
                let label = format!("添加节点：{}", node.name.trim());
                candidate.add_node(node)?;
                (label, None)
            }
            BusMatrixBridgeCommand::RemoveNode(id) => {
                let removed = candidate.remove_node(id)?;
                (format!("移除节点：{}", removed.name.trim()), None)
            }
            BusMatrixBridgeCommand::UpdateNodeState {
                id,
                muted,
                solo,
                solo_safe,
                latency_samples,
                name,
                channels,
            } => {
                let mut snapshot = candidate.to_snapshot();
                let node = snapshot
                    .nodes
                    .get_mut(&id)
                    .ok_or(BusMatrixError::NodeNotFound { node: id })?;
                if let Some(val) = muted {
                    node.muted = val;
                }
                if let Some(val) = solo {
                    node.solo = val;
                }
                if let Some(val) = solo_safe {
                    node.solo_safe = val;
                }
                if let Some(val) = latency_samples {
                    node.latency_samples = val;
                }
                if let Some(val) = name {
                    node.name = val;
                }
                if let Some(val) = channels {
                    node.channels = val;
                }
                let node_name = node.name.trim().to_string();
                candidate = BusMatrixRoutingGraph::from_snapshot(snapshot)?;
                (format!("更新节点状态：{node_name}"), None)
            }
            BusMatrixBridgeCommand::AddEdge {
                source,
                target,
                gain_db,
                pan,
                tap_point,
                phase_invert,
                enabled,
            } => {
                let edge_id = candidate.add_edge(
                    source,
                    target,
                    gain_db,
                    pan,
                    tap_point,
                    phase_invert,
                    enabled,
                )?;
                let label = format!("添加路由连接 #{edge_id}（{}）", tap_point.label_zh());
                (label, Some(edge_id))
            }
            BusMatrixBridgeCommand::RemoveEdge(id) => {
                candidate.remove_edge(id)?;
                (format!("移除路由连接 #{id}"), None)
            }
            BusMatrixBridgeCommand::SetEdgeEnabled { id, enabled } => {
                candidate.set_edge_enabled(id, enabled)?;
                let state_text = if enabled { "启用" } else { "禁用" };
                (format!("{state_text}路由连接 #{id}"), None)
            }
            BusMatrixBridgeCommand::SetEdgeGainDb { id, gain_db } => {
                candidate.set_edge_gain_db(id, gain_db)?;
                (format!("调整连接 #{id} 增益为 {gain_db:.1} dB"), None)
            }
            BusMatrixBridgeCommand::SetEdgePan { id, pan } => {
                candidate.set_edge_pan(id, pan)?;
                (format!("调整连接 #{id} 声像为 {pan:.2}"), None)
            }
            BusMatrixBridgeCommand::SetEdgeTapPoint { id, tap_point } => {
                let mut snapshot = candidate.to_snapshot();
                let (source, target) = match snapshot.edges.get(&id) {
                    Some(edge) => (edge.source, edge.target),
                    None => return Err(BusMatrixError::EdgeNotFound { edge: id }.into()),
                };
                let duplicate = snapshot.edges.values().any(|edge| {
                    edge.id != id
                        && edge.source == source
                        && edge.target == target
                        && edge.tap_point == tap_point
                });
                if duplicate {
                    return Err(BusMatrixBridgeError::DuplicateTapTarget {
                        edge: id,
                        source_node: source,
                        target,
                        tap_point: tap_point.label_zh(),
                    });
                }
                if let Some(edge) = snapshot.edges.get_mut(&id) {
                    edge.tap_point = tap_point;
                }
                candidate = BusMatrixRoutingGraph::from_snapshot(snapshot)?;
                (
                    format!("切换连接 #{id} 抽头点为“{}”", tap_point.label_zh()),
                    None,
                )
            }
            BusMatrixBridgeCommand::SetEdgePhaseInvert { id, phase_invert } => {
                let mut snapshot = candidate.to_snapshot();
                let edge = snapshot
                    .edges
                    .get_mut(&id)
                    .ok_or(BusMatrixError::EdgeNotFound { edge: id })?;
                edge.phase_invert = phase_invert;
                candidate = BusMatrixRoutingGraph::from_snapshot(snapshot)?;
                let phase_text = if phase_invert {
                    "开启反相"
                } else {
                    "关闭反相"
                };
                (format!("连接 #{id} {phase_text}"), None)
            }
        };

        candidate.validate_matrix()?;
        let new_checksum = candidate.deterministic_checksum_fnv1a64()?;

        if let Some(tx) = self.active_tx.as_mut() {
            self.graph = candidate;
            tx.mutation_count = tx.mutation_count.saturating_add(1);
            let status = format!("事务内已执行：{label_zh}");
            self.last_status_zh = status.clone();
            return Ok(BusMatrixCommandResult {
                revision: self.revision,
                checksum_fnv1a64: new_checksum,
                created_edge_id,
                status_zh: status,
            });
        }

        let (prev_snapshot, prev_checksum) = self.snapshot_with_checksum()?;
        let prev_revision = self.revision;
        self.push_undo_entry(HistoryEntry {
            label_zh: label_zh.clone(),
            snapshot: prev_snapshot,
            checksum_fnv1a64: prev_checksum,
            revision: prev_revision,
        });
        self.redo_stack.clear();
        self.graph = candidate;
        self.revision = self.revision.saturating_add(1);
        self.last_status_zh = label_zh.clone();

        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: new_checksum,
            created_edge_id,
            status_zh: label_zh,
        })
    }

    pub fn add_node(
        &mut self,
        node: BusNode,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::AddNode(node))
    }

    pub fn remove_node(
        &mut self,
        id: BusNodeId,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::RemoveNode(id))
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
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::AddEdge {
            source,
            target,
            gain_db,
            pan,
            tap_point,
            phase_invert,
            enabled,
        })
    }

    pub fn remove_edge(
        &mut self,
        id: RoutingEdgeId,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::RemoveEdge(id))
    }

    pub fn set_edge_enabled(
        &mut self,
        id: RoutingEdgeId,
        enabled: bool,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::SetEdgeEnabled { id, enabled })
    }

    pub fn set_edge_gain_db(
        &mut self,
        id: RoutingEdgeId,
        gain_db: f64,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::SetEdgeGainDb { id, gain_db })
    }

    pub fn set_edge_pan(
        &mut self,
        id: RoutingEdgeId,
        pan: f64,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::SetEdgePan { id, pan })
    }

    pub fn set_edge_tap_point(
        &mut self,
        id: RoutingEdgeId,
        tap_point: RoutingTapPoint,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::SetEdgeTapPoint { id, tap_point })
    }

    pub fn set_edge_phase_invert(
        &mut self,
        id: RoutingEdgeId,
        phase_invert: bool,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        self.apply_command(BusMatrixBridgeCommand::SetEdgePhaseInvert { id, phase_invert })
    }

    pub fn undo(&mut self) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        if self.active_tx.is_some() {
            return Err(BusMatrixBridgeError::TransactionAlreadyActive);
        }
        let entry = match self.undo_stack.pop() {
            Some(entry) => entry,
            None => return Err(BusMatrixBridgeError::NothingToUndo),
        };
        let restored = match BusMatrixRoutingGraph::from_snapshot(entry.snapshot.clone()) {
            Ok(graph) => graph,
            Err(err) => {
                self.undo_stack.push(entry);
                return Err(err.into());
            }
        };
        let restored_checksum = restored.deterministic_checksum_fnv1a64()?;
        if restored_checksum != entry.checksum_fnv1a64 {
            let expected = entry.checksum_fnv1a64;
            self.undo_stack.push(entry);
            return Err(BusMatrixBridgeError::ChecksumMismatch {
                expected,
                actual: restored_checksum,
            });
        }
        let (current_snapshot, current_checksum) = self.snapshot_with_checksum()?;
        let current_revision = self.revision;
        self.redo_stack.push(HistoryEntry {
            label_zh: entry.label_zh.clone(),
            snapshot: current_snapshot,
            checksum_fnv1a64: current_checksum,
            revision: current_revision,
        });
        self.graph = restored;
        self.revision = entry.revision;
        let status = format!("已撤销：{}", entry.label_zh);
        self.last_status_zh = status.clone();
        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: restored_checksum,
            created_edge_id: None,
            status_zh: status,
        })
    }

    pub fn redo(&mut self) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        if self.active_tx.is_some() {
            return Err(BusMatrixBridgeError::TransactionAlreadyActive);
        }
        let entry = match self.redo_stack.pop() {
            Some(entry) => entry,
            None => return Err(BusMatrixBridgeError::NothingToRedo),
        };
        let restored = match BusMatrixRoutingGraph::from_snapshot(entry.snapshot.clone()) {
            Ok(graph) => graph,
            Err(err) => {
                self.redo_stack.push(entry);
                return Err(err.into());
            }
        };
        let restored_checksum = restored.deterministic_checksum_fnv1a64()?;
        if restored_checksum != entry.checksum_fnv1a64 {
            let expected = entry.checksum_fnv1a64;
            self.redo_stack.push(entry);
            return Err(BusMatrixBridgeError::ChecksumMismatch {
                expected,
                actual: restored_checksum,
            });
        }
        let (current_snapshot, current_checksum) = self.snapshot_with_checksum()?;
        let current_revision = self.revision;
        self.push_undo_entry(HistoryEntry {
            label_zh: entry.label_zh.clone(),
            snapshot: current_snapshot,
            checksum_fnv1a64: current_checksum,
            revision: current_revision,
        });
        self.graph = restored;
        self.revision = entry.revision;
        let status = format!("已重做：{}", entry.label_zh);
        self.last_status_zh = status.clone();
        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: restored_checksum,
            created_edge_id: None,
            status_zh: status,
        })
    }

    pub fn restore_snapshot_verified(
        &mut self,
        snapshot: MatrixSnapshot,
        expected_checksum: u64,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        if self.active_tx.is_some() {
            return Err(BusMatrixBridgeError::TransactionAlreadyActive);
        }
        let restored = BusMatrixRoutingGraph::from_snapshot(snapshot)?;
        let actual_checksum = restored.deterministic_checksum_fnv1a64()?;
        if actual_checksum != expected_checksum {
            return Err(BusMatrixBridgeError::ChecksumMismatch {
                expected: expected_checksum,
                actual: actual_checksum,
            });
        }
        let (prev_snapshot, prev_checksum) = self.snapshot_with_checksum()?;
        let prev_revision = self.revision;
        self.push_undo_entry(HistoryEntry {
            label_zh: String::from("恢复已校验快照"),
            snapshot: prev_snapshot,
            checksum_fnv1a64: prev_checksum,
            revision: prev_revision,
        });
        self.redo_stack.clear();
        self.graph = restored;
        self.revision = self.revision.saturating_add(1);
        let status = String::from("已恢复经校验和验证的路由矩阵快照");
        self.last_status_zh = status.clone();
        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: actual_checksum,
            created_edge_id: None,
            status_zh: status,
        })
    }

    pub fn restore_from_json(
        &mut self,
        json: &str,
    ) -> Result<BusMatrixCommandResult, BusMatrixBridgeError> {
        if self.active_tx.is_some() {
            return Err(BusMatrixBridgeError::TransactionAlreadyActive);
        }
        let restored = BusMatrixRoutingGraph::from_json_str(json)?;
        let checksum = restored.deterministic_checksum_fnv1a64()?;
        let (prev_snapshot, prev_checksum) = self.snapshot_with_checksum()?;
        let prev_revision = self.revision;
        self.push_undo_entry(HistoryEntry {
            label_zh: String::from("从 JSON 导入路由矩阵"),
            snapshot: prev_snapshot,
            checksum_fnv1a64: prev_checksum,
            revision: prev_revision,
        });
        self.redo_stack.clear();
        self.graph = restored;
        self.revision = self.revision.saturating_add(1);
        let status = format!(
            "已导入路由矩阵：{} 个节点，{} 条连接",
            self.graph.nodes().len(),
            self.graph.edges().len()
        );
        self.last_status_zh = status.clone();
        Ok(BusMatrixCommandResult {
            revision: self.revision,
            checksum_fnv1a64: checksum,
            created_edge_id: None,
            status_zh: status,
        })
    }

    fn push_undo_entry(&mut self, entry: HistoryEntry) {
        if self.undo_stack.len() >= self.max_history_depth {
            let overflow = self.undo_stack.len() + 1 - self.max_history_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.undo_stack.push(entry);
    }
}

fn validate_history_depth(depth: usize) -> Result<(), BusMatrixBridgeError> {
    if !(MIN_HISTORY_DEPTH..=MAX_HISTORY_DEPTH).contains(&depth) {
        return Err(BusMatrixBridgeError::InvalidHistoryDepth {
            depth,
            min: MIN_HISTORY_DEPTH,
            max: MAX_HISTORY_DEPTH,
        });
    }
    Ok(())
}

fn snapshot_checksum_fnv1a64(snapshot: &MatrixSnapshot) -> Result<u64, BusMatrixBridgeError> {
    let json = serde_json::to_string(snapshot).map_err(|err| {
        BusMatrixBridgeError::SerializationFailed {
            detail: err.to_string(),
        }
    })?;
    Ok(fnv1a_64(json.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_node(id: u64, name: &str, kind: BusKind, latency_samples: u32) -> BusNode {
        BusNode {
            id: BusNodeId::new(id),
            name: String::from(name),
            kind,
            channels: 2,
            latency_samples,
            muted: false,
            solo: false,
            solo_safe: false,
        }
    }

    #[test]
    fn model_enum_mapping_roundtrips() {
        assert_eq!(
            map_model_bus_kind_to_matrix(ModelBusKind::Group),
            BusKind::SubGroup
        );
        assert_eq!(
            map_model_bus_kind_to_matrix(ModelBusKind::Return),
            BusKind::AuxFx
        );
        assert_eq!(
            map_matrix_bus_kind_to_model(BusKind::SubGroup),
            Some(ModelBusKind::Group)
        );
        assert_eq!(
            map_matrix_bus_kind_to_model(BusKind::AuxFx),
            Some(ModelBusKind::Return)
        );
        assert_eq!(map_matrix_bus_kind_to_model(BusKind::Track), None);
        assert_eq!(map_matrix_bus_kind_to_model(BusKind::Sidechain), None);
        assert_eq!(map_matrix_bus_kind_to_model(BusKind::Master), None);

        assert_eq!(
            map_model_send_tap_to_matrix(ModelSendTap::PreFader),
            RoutingTapPoint::PreFader
        );
        assert_eq!(
            map_model_send_tap_to_matrix(ModelSendTap::PostFader),
            RoutingTapPoint::PostFader
        );
        assert_eq!(
            map_matrix_tap_to_model_send_tap(RoutingTapPoint::PreFader),
            Some(ModelSendTap::PreFader)
        );
        assert_eq!(
            map_matrix_tap_to_model_send_tap(RoutingTapPoint::PostFader),
            Some(ModelSendTap::PostFader)
        );
        assert_eq!(
            map_matrix_tap_to_model_send_tap(RoutingTapPoint::PostFx),
            None
        );
    }

    #[test]
    fn add_edge_tap_switch_gain_pan_phase_and_undo_redo() -> Result<(), BusMatrixBridgeError> {
        let mut bridge = BusMatrixRoutingBridge::new();
        bridge.add_node(sample_node(1, "主唱", BusKind::Track, 64))?;
        bridge.add_node(sample_node(2, "人声编组", BusKind::SubGroup, 128))?;
        bridge.add_node(sample_node(3, "主输出", BusKind::Master, 32))?;

        let add_res = bridge.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -3.0,
            -0.25,
            RoutingTapPoint::PostFader,
            false,
            true,
        )?;
        let edge_id = match add_res.created_edge_id {
            Some(id) => id,
            None => return Err(BusMatrixBridgeError::NothingToUndo),
        };

        bridge.set_edge_tap_point(edge_id, RoutingTapPoint::PreFader)?;
        bridge.set_edge_gain_db(edge_id, 0.0)?;
        bridge.set_edge_pan(edge_id, 0.5)?;
        bridge.set_edge_phase_invert(edge_id, true)?;
        let checksum_after = bridge.checksum_fnv1a64()?;

        if let Some(edge) = bridge.graph().edge(edge_id) {
            assert_eq!(edge.tap_point, RoutingTapPoint::PreFader);
            assert_eq!(edge.gain_db, 0.0);
            assert_eq!(edge.pan, 0.5);
            assert!(edge.phase_invert);
        } else {
            return Err(BusMatrixError::EdgeNotFound { edge: edge_id }.into());
        }

        let undo_phase = bridge.undo()?;
        assert!(undo_phase.status_zh.contains("已撤销"));
        assert!(bridge.can_redo());

        let redo_phase = bridge.redo()?;
        assert_eq!(redo_phase.checksum_fnv1a64, checksum_after);
        assert!(redo_phase.status_zh.contains("已重做"));

        Ok(())
    }

    #[test]
    fn duplicate_tap_switch_is_atomic_and_chinese() -> Result<(), BusMatrixBridgeError> {
        let mut bridge = BusMatrixRoutingBridge::new();
        bridge.add_node(sample_node(1, "底鼓", BusKind::Track, 16))?;
        bridge.add_node(sample_node(2, "鼓组", BusKind::SubGroup, 32))?;
        let e1 = match bridge
            .add_edge(
                BusNodeId::new(1),
                BusNodeId::new(2),
                0.0,
                0.0,
                RoutingTapPoint::PreFader,
                false,
                true,
            )?
            .created_edge_id
        {
            Some(id) => id,
            None => return Err(BusMatrixBridgeError::NothingToUndo),
        };
        let _e2 = bridge.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -6.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )?;
        let before_rev = bridge.revision();
        let err = bridge.set_edge_tap_point(e1, RoutingTapPoint::PostFader);
        assert!(matches!(
            err,
            Err(BusMatrixBridgeError::DuplicateTapTarget { .. })
        ));
        if let Err(detail) = err {
            let text = detail.to_string();
            assert!(text.contains("推子后"));
        }
        assert_eq!(bridge.revision(), before_rev);
        Ok(())
    }

    #[test]
    fn transaction_commit_and_rollback_boundaries() -> Result<(), BusMatrixBridgeError> {
        let mut bridge = BusMatrixRoutingBridge::new();
        bridge.add_node(sample_node(1, "吉他", BusKind::Track, 32))?;
        bridge.add_node(sample_node(2, "混响", BusKind::AuxFx, 64))?;
        let base_checksum = bridge.checksum_fnv1a64()?;
        let base_rev = bridge.revision();
        let base_undo = bridge.undo_depth();

        bridge.begin_transaction("吉他混响路由批量设置")?;
        assert!(bridge.in_transaction());
        assert!(matches!(
            bridge.begin_transaction("重复开启"),
            Err(BusMatrixBridgeError::TransactionAlreadyActive)
        ));
        assert!(matches!(
            bridge.undo(),
            Err(BusMatrixBridgeError::TransactionAlreadyActive)
        ));
        bridge.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -12.0,
            0.1,
            RoutingTapPoint::PostFx,
            false,
            true,
        )?;
        let rolled = bridge.rollback_transaction()?;
        assert_eq!(rolled.checksum_fnv1a64, base_checksum);
        assert_eq!(rolled.revision, base_rev);
        assert_eq!(bridge.undo_depth(), base_undo);
        assert_eq!(bridge.graph().edges().len(), 0);

        bridge.begin_transaction("提交测试")?;
        bridge.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            -6.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )?;
        bridge.add_node(sample_node(3, "主输出", BusKind::Master, 16))?;
        let committed = bridge.commit_transaction()?;
        assert_eq!(committed.revision, base_rev + 1);
        assert_eq!(bridge.undo_depth(), base_undo + 1);
        assert_eq!(bridge.graph().edges().len(), 1);
        assert_eq!(bridge.graph().nodes().len(), 3);

        let undone = bridge.undo()?;
        assert_eq!(undone.checksum_fnv1a64, base_checksum);
        assert_eq!(bridge.graph().edges().len(), 0);
        assert_eq!(bridge.graph().nodes().len(), 2);
        Ok(())
    }

    #[test]
    fn checksum_verification_and_history_bounds() -> Result<(), BusMatrixBridgeError> {
        assert!(matches!(
            BusMatrixRoutingBridge::with_max_history(0),
            Err(BusMatrixBridgeError::InvalidHistoryDepth { .. })
        ));
        assert!(matches!(
            BusMatrixRoutingBridge::with_max_history(MAX_HISTORY_DEPTH + 1),
            Err(BusMatrixBridgeError::InvalidHistoryDepth { .. })
        ));

        let mut bridge = BusMatrixRoutingBridge::with_max_history(2)?;
        bridge.add_node(sample_node(1, "贝斯", BusKind::Track, 16))?;
        bridge.add_node(sample_node(2, "低音编组", BusKind::SubGroup, 32))?;
        bridge.add_node(sample_node(3, "主输出", BusKind::Master, 16))?;
        assert_eq!(bridge.undo_depth(), 2);

        let (snapshot, checksum) = bridge.snapshot_with_checksum()?;
        let mismatch = bridge.restore_snapshot_verified(snapshot.clone(), checksum ^ 1);
        assert!(matches!(
            mismatch,
            Err(BusMatrixBridgeError::ChecksumMismatch { .. })
        ));

        let restored = bridge.restore_snapshot_verified(snapshot, checksum)?;
        assert_eq!(restored.checksum_fnv1a64, checksum);

        let summary = bridge.summary()?;
        assert_eq!(summary.node_count, 3);
        assert!(summary.status_zh.contains("就绪"));
        Ok(())
    }

    #[test]
    fn cycle_rejection_and_json_roundtrip() -> Result<(), BusMatrixBridgeError> {
        let mut bridge = BusMatrixRoutingBridge::new();
        bridge.add_node(sample_node(1, "编组A", BusKind::SubGroup, 16))?;
        bridge.add_node(sample_node(2, "编组B", BusKind::SubGroup, 32))?;
        bridge.add_edge(
            BusNodeId::new(1),
            BusNodeId::new(2),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        )?;
        let before_rev = bridge.revision();
        let cycle_err = bridge.add_edge(
            BusNodeId::new(2),
            BusNodeId::new(1),
            0.0,
            0.0,
            RoutingTapPoint::PostFader,
            false,
            true,
        );
        assert!(matches!(
            cycle_err,
            Err(BusMatrixBridgeError::Core(
                BusMatrixError::FeedbackCycleDetected { .. }
            ))
        ));
        assert_eq!(bridge.revision(), before_rev);

        let json = bridge.to_json_string()?;
        let mut imported = BusMatrixRoutingBridge::new();
        imported.restore_from_json(&json)?;
        assert_eq!(imported.checksum_fnv1a64()?, bridge.checksum_fnv1a64()?);
        Ok(())
    }
}
