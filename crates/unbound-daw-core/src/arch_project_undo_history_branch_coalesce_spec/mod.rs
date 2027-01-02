use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UndoNodeId(pub u64);

impl fmt::Display for UndoNodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "节点#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UndoOperationKind {
    ParameterDrag,
    ClipMove,
    ClipResize,
    AutomationDraw,
    FaderMove,
    PanMove,
    DiscreteEdit,
    MacroSnapshot,
}

impl UndoOperationKind {
    pub fn is_coalescible(self) -> bool {
        !matches!(self, Self::DiscreteEdit | Self::MacroSnapshot)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoalesceScopeKey {
    pub track_id: String,
    pub target_id: String,
    pub param_id: String,
    pub operation_kind: UndoOperationKind,
}

impl CoalesceScopeKey {
    pub fn new(
        track_id: impl Into<String>,
        target_id: impl Into<String>,
        param_id: impl Into<String>,
        operation_kind: UndoOperationKind,
    ) -> Result<Self, UndoHistoryError> {
        let track_id = track_id.into();
        let target_id = target_id.into();
        let param_id = param_id.into();
        if track_id.trim().is_empty() || target_id.trim().is_empty() || param_id.trim().is_empty() {
            return Err(UndoHistoryError::InvalidScopeKey);
        }
        Ok(Self {
            track_id,
            target_id,
            param_id,
            operation_kind,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BranchRetentionPolicy {
    KeepAll,
    KeepRecentPerBranch { max_inactive_branches: usize },
    PruneInactiveAfterMs { max_age_ms: u64 },
    KeepPinnedAndRecent { max_inactive_branches: usize },
    LinearizeDiscardAlternatives,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryEvictionPolicy {
    OldestInactiveBranchFirst,
    LargestInactiveBranchFirst,
    OldestRootPrefixCompress,
    FailOnOverBudget,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoHistoryPolicy {
    pub coalesce_window_ms: u64,
    pub max_coalesce_span_ms: u64,
    pub max_coalesced_events: usize,
    pub max_total_nodes: usize,
    pub max_depth: usize,
    pub max_memory_bytes: usize,
    pub soft_memory_watermark_percent: u8,
    pub branch_retention: BranchRetentionPolicy,
    pub eviction_policy: MemoryEvictionPolicy,
    pub preserve_saved_baseline: bool,
    pub preserve_pinned_nodes: bool,
}

impl Default for UndoHistoryPolicy {
    fn default() -> Self {
        Self {
            coalesce_window_ms: 250,
            max_coalesce_span_ms: 5_000,
            max_coalesced_events: 512,
            max_total_nodes: 2_000,
            max_depth: 500,
            max_memory_bytes: 64 * 1024 * 1024,
            soft_memory_watermark_percent: 85,
            branch_retention: BranchRetentionPolicy::KeepPinnedAndRecent {
                max_inactive_branches: 16,
            },
            eviction_policy: MemoryEvictionPolicy::OldestInactiveBranchFirst,
            preserve_saved_baseline: true,
            preserve_pinned_nodes: true,
        }
    }
}

impl UndoHistoryPolicy {
    pub fn validate(&self) -> Result<(), UndoHistoryError> {
        if self.max_coalesce_span_ms < self.coalesce_window_ms {
            return Err(UndoHistoryError::InvalidPolicy(
                "最大合并跨度不能小于连续拖拽合并窗口".to_owned(),
            ));
        }
        if self.max_coalesced_events == 0 {
            return Err(UndoHistoryError::InvalidPolicy(
                "单节点最大合并事件数必须大于 0".to_owned(),
            ));
        }
        if self.max_total_nodes < 2 {
            return Err(UndoHistoryError::InvalidPolicy(
                "历史树节点上限至少为 2".to_owned(),
            ));
        }
        if self.max_depth == 0 {
            return Err(UndoHistoryError::InvalidPolicy(
                "历史树最大深度必须大于 0".to_owned(),
            ));
        }
        if self.max_memory_bytes == 0 {
            return Err(UndoHistoryError::InvalidPolicy(
                "内存上限字节数必须大于 0".to_owned(),
            ));
        }
        if self.soft_memory_watermark_percent == 0 || self.soft_memory_watermark_percent > 100 {
            return Err(UndoHistoryError::InvalidPolicy(
                "软内存水位百分比必须在 1 到 100 之间".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn soft_memory_threshold_bytes(&self) -> usize {
        let numerator =
            (self.max_memory_bytes as u128) * (self.soft_memory_watermark_percent as u128);
        (numerator / 100) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndoHistoryError {
    EmptyLabel,
    InvalidScopeKey,
    InvalidPolicy(String),
    NodeNotFound(UndoNodeId),
    NotDirectChild {
        parent: UndoNodeId,
        child: UndoNodeId,
    },
    DuplicateNodeId(UndoNodeId),
    InvalidTimestamp {
        previous_ms: u64,
        incoming_ms: u64,
    },
    MemoryLimitExceeded {
        current_bytes: usize,
        limit_bytes: usize,
    },
    NodeLimitExceeded {
        current_nodes: usize,
        limit_nodes: usize,
    },
    DepthLimitExceeded {
        current_depth: usize,
        limit_depth: usize,
    },
    NoUndoTarget,
    NoRedoTarget,
    CannotEvictProtectedNode {
        required_bytes: usize,
        remaining_bytes: usize,
    },
    CorruptedTree(String),
}

impl fmt::Display for UndoHistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "撤销历史节点名称不能为空"),
            Self::InvalidScopeKey => write!(f, "合并作用域键的轨道、目标或参数标识不能为空"),
            Self::InvalidPolicy(reason) => write!(f, "撤销历史策略配置无效：{reason}"),
            Self::NodeNotFound(id) => write!(f, "未找到指定的历史节点：{id}"),
            Self::NotDirectChild { parent, child } => {
                write!(f, "目标节点 {child} 不是当前节点 {parent} 的直接子分支")
            }
            Self::DuplicateNodeId(id) => write!(f, "历史树中已存在重复节点标识：{id}"),
            Self::InvalidTimestamp {
                previous_ms,
                incoming_ms,
            } => write!(
                f,
                "事件时间戳发生回退：上一时间 {previous_ms} 毫秒，当前时间 {incoming_ms} 毫秒"
            ),
            Self::MemoryLimitExceeded {
                current_bytes,
                limit_bytes,
            } => write!(
                f,
                "撤销历史内存超出上限：当前 {current_bytes} 字节，上限 {limit_bytes} 字节"
            ),
            Self::NodeLimitExceeded {
                current_nodes,
                limit_nodes,
            } => write!(
                f,
                "撤销历史节点数量超出上限：当前 {current_nodes}，上限 {limit_nodes}"
            ),
            Self::DepthLimitExceeded {
                current_depth,
                limit_depth,
            } => write!(
                f,
                "撤销历史深度超出上限：当前 {current_depth}，上限 {limit_depth}"
            ),
            Self::NoUndoTarget => write!(f, "已位于历史根节点，无法继续撤销"),
            Self::NoRedoTarget => write!(f, "当前节点没有可重做的子分支"),
            Self::CannotEvictProtectedNode {
                required_bytes,
                remaining_bytes,
            } => write!(
                f,
                "受保护节点阻止进一步裁剪：需释放 {required_bytes} 字节，当前仍占用 {remaining_bytes} 字节"
            ),
            Self::CorruptedTree(detail) => write!(f, "撤销历史树结构校验失败：{detail}"),
        }
    }
}

impl std::error::Error for UndoHistoryError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoNode {
    pub id: UndoNodeId,
    pub parent: Option<UndoNodeId>,
    pub children: Vec<UndoNodeId>,
    pub preferred_child: Option<UndoNodeId>,
    pub label: String,
    pub operation_kind: UndoOperationKind,
    pub scope_key: Option<CoalesceScopeKey>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub payload_bytes: usize,
    pub metadata_bytes: usize,
    pub coalesced_count: usize,
    pub coalesce_closed: bool,
    pub pinned: bool,
    pub saved_marker: bool,
}

impl UndoNode {
    pub fn total_bytes(&self) -> usize {
        self.payload_bytes.saturating_add(self.metadata_bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoMutationInput {
    pub label: String,
    pub operation_kind: UndoOperationKind,
    pub scope_key: Option<CoalesceScopeKey>,
    pub timestamp_ms: u64,
    pub payload_bytes: usize,
    pub metadata_bytes: usize,
    pub force_barrier: bool,
    pub pinned: bool,
}

impl UndoMutationInput {
    pub fn discrete(label: impl Into<String>, timestamp_ms: u64, payload_bytes: usize) -> Self {
        Self {
            label: label.into(),
            operation_kind: UndoOperationKind::DiscreteEdit,
            scope_key: None,
            timestamp_ms,
            payload_bytes,
            metadata_bytes: 0,
            force_barrier: false,
            pinned: false,
        }
    }

    pub fn drag(
        label: impl Into<String>,
        scope_key: CoalesceScopeKey,
        timestamp_ms: u64,
        payload_bytes: usize,
    ) -> Self {
        let operation_kind = scope_key.operation_kind;
        Self {
            label: label.into(),
            operation_kind,
            scope_key: Some(scope_key),
            timestamp_ms,
            payload_bytes,
            metadata_bytes: 0,
            force_barrier: false,
            pinned: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushOutcome {
    Created {
        node_id: UndoNodeId,
        branched: bool,
    },
    Coalesced {
        node_id: UndoNodeId,
        coalesced_count: usize,
        elapsed_ms: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchDescriptor {
    pub tip_node_id: UndoNodeId,
    pub fork_node_id: UndoNodeId,
    pub last_updated_ms: u64,
    pub unique_node_count: usize,
    pub unique_bytes: usize,
    pub contains_pinned: bool,
    pub contains_saved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PruneReport {
    pub removed_nodes: Vec<UndoNodeId>,
    pub removed_branches: usize,
    pub compressed_root_nodes: usize,
    pub reclaimed_bytes: usize,
    pub final_memory_bytes: usize,
    pub final_node_count: usize,
    pub within_budget: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoHistorySummary {
    pub total_nodes: usize,
    pub total_branches: usize,
    pub active_depth: usize,
    pub max_depth_seen: usize,
    pub current_node: UndoNodeId,
    pub root_node: UndoNodeId,
    pub saved_node: Option<UndoNodeId>,
    pub pinned_count: usize,
    pub total_memory_bytes: usize,
    pub memory_budget_bytes: usize,
    pub memory_usage_percent: u8,
    pub can_undo: bool,
    pub can_redo: bool,
    pub redo_branch_count: usize,
}

#[derive(Clone, Debug)]
pub struct UndoHistoryTree {
    policy: UndoHistoryPolicy,
    nodes: BTreeMap<UndoNodeId, UndoNode>,
    root_id: UndoNodeId,
    current_id: UndoNodeId,
    saved_id: Option<UndoNodeId>,
    next_id: u64,
    total_memory_bytes: usize,
}

impl UndoHistoryTree {
    pub fn new(
        policy: UndoHistoryPolicy,
        root_label: impl Into<String>,
        root_timestamp_ms: u64,
        root_bytes: usize,
    ) -> Result<Self, UndoHistoryError> {
        policy.validate()?;
        let label = root_label.into();
        if label.trim().is_empty() {
            return Err(UndoHistoryError::EmptyLabel);
        }
        if root_bytes > policy.max_memory_bytes {
            return Err(UndoHistoryError::MemoryLimitExceeded {
                current_bytes: root_bytes,
                limit_bytes: policy.max_memory_bytes,
            });
        }
        let root_id = UndoNodeId(1);
        let root = UndoNode {
            id: root_id,
            parent: None,
            children: Vec::new(),
            preferred_child: None,
            label,
            operation_kind: UndoOperationKind::MacroSnapshot,
            scope_key: None,
            created_at_ms: root_timestamp_ms,
            updated_at_ms: root_timestamp_ms,
            payload_bytes: root_bytes,
            metadata_bytes: 0,
            coalesced_count: 1,
            coalesce_closed: true,
            pinned: false,
            saved_marker: policy.preserve_saved_baseline,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root);
        let saved_id = if policy.preserve_saved_baseline {
            Some(root_id)
        } else {
            None
        };
        Ok(Self {
            policy,
            nodes,
            root_id,
            current_id: root_id,
            saved_id,
            next_id: 2,
            total_memory_bytes: root_bytes,
        })
    }

    pub fn policy(&self) -> &UndoHistoryPolicy {
        &self.policy
    }

    pub fn root_id(&self) -> UndoNodeId {
        self.root_id
    }

    pub fn current_id(&self) -> UndoNodeId {
        self.current_id
    }

    pub fn saved_id(&self) -> Option<UndoNodeId> {
        self.saved_id
    }

    pub fn node(&self, id: UndoNodeId) -> Option<&UndoNode> {
        self.nodes.get(&id)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn total_memory_bytes(&self) -> usize {
        self.total_memory_bytes
    }

    pub fn close_coalesce_barrier(&mut self) {
        if let Some(current) = self.nodes.get_mut(&self.current_id) {
            current.coalesce_closed = true;
        }
    }

    pub fn push(
        &mut self,
        input: UndoMutationInput,
    ) -> Result<(PushOutcome, PruneReport), UndoHistoryError> {
        if input.label.trim().is_empty() {
            return Err(UndoHistoryError::EmptyLabel);
        }
        let current_snapshot = self
            .nodes
            .get(&self.current_id)
            .cloned()
            .ok_or(UndoHistoryError::NodeNotFound(self.current_id))?;

        if input.timestamp_ms < current_snapshot.updated_at_ms {
            return Err(UndoHistoryError::InvalidTimestamp {
                previous_ms: current_snapshot.updated_at_ms,
                incoming_ms: input.timestamp_ms,
            });
        }

        let incoming_bytes = input.payload_bytes.saturating_add(input.metadata_bytes);
        if self.policy.eviction_policy == MemoryEvictionPolicy::FailOnOverBudget {
            let can_coalesce = self.can_coalesce_with(&current_snapshot, &input);
            let projected_bytes = if can_coalesce {
                self.total_memory_bytes
                    .saturating_sub(current_snapshot.total_bytes())
                    .saturating_add(incoming_bytes)
            } else {
                self.total_memory_bytes.saturating_add(incoming_bytes)
            };
            if projected_bytes > self.policy.max_memory_bytes {
                return Err(UndoHistoryError::MemoryLimitExceeded {
                    current_bytes: projected_bytes,
                    limit_bytes: self.policy.max_memory_bytes,
                });
            }
            if !can_coalesce && self.nodes.len().saturating_add(1) > self.policy.max_total_nodes {
                return Err(UndoHistoryError::NodeLimitExceeded {
                    current_nodes: self.nodes.len().saturating_add(1),
                    limit_nodes: self.policy.max_total_nodes,
                });
            }
        }

        if self.can_coalesce_with(&current_snapshot, &input) {
            let old_bytes = current_snapshot.total_bytes();
            let elapsed_ms = input
                .timestamp_ms
                .saturating_sub(current_snapshot.created_at_ms);
            let coalesced_count = if let Some(current) = self.nodes.get_mut(&self.current_id) {
                current.label = input.label;
                current.updated_at_ms = input.timestamp_ms;
                current.payload_bytes = input.payload_bytes;
                current.metadata_bytes = input.metadata_bytes;
                current.coalesced_count = current.coalesced_count.saturating_add(1);
                if input.pinned {
                    current.pinned = true;
                }
                current.coalesced_count
            } else {
                return Err(UndoHistoryError::NodeNotFound(self.current_id));
            };
            self.total_memory_bytes = self
                .total_memory_bytes
                .saturating_sub(old_bytes)
                .saturating_add(incoming_bytes);
            let report = self.enforce_limits(input.timestamp_ms)?;
            return Ok((
                PushOutcome::Coalesced {
                    node_id: self.current_id,
                    coalesced_count,
                    elapsed_ms,
                },
                report,
            ));
        }

        let new_depth = self.depth_of(self.current_id)?.saturating_add(1);
        if new_depth > self.policy.max_depth {
            if self.policy.eviction_policy == MemoryEvictionPolicy::OldestRootPrefixCompress {
                let _ = self.compress_root_prefix(1)?;
            } else {
                return Err(UndoHistoryError::DepthLimitExceeded {
                    current_depth: new_depth,
                    limit_depth: self.policy.max_depth,
                });
            }
        }
        let verified_depth = self.depth_of(self.current_id)?.saturating_add(1);
        if verified_depth > self.policy.max_depth {
            return Err(UndoHistoryError::DepthLimitExceeded {
                current_depth: verified_depth,
                limit_depth: self.policy.max_depth,
            });
        }

        let new_id = UndoNodeId(self.next_id);
        if self.nodes.contains_key(&new_id) {
            return Err(UndoHistoryError::DuplicateNodeId(new_id));
        }
        self.next_id = self.next_id.saturating_add(1);

        let branched = !current_snapshot.children.is_empty();
        if let Some(parent) = self.nodes.get_mut(&self.current_id) {
            parent.coalesce_closed = true;
            parent.children.push(new_id);
            parent.preferred_child = Some(new_id);
        }

        let new_node = UndoNode {
            id: new_id,
            parent: Some(self.current_id),
            children: Vec::new(),
            preferred_child: None,
            label: input.label,
            operation_kind: input.operation_kind,
            scope_key: input.scope_key,
            created_at_ms: input.timestamp_ms,
            updated_at_ms: input.timestamp_ms,
            payload_bytes: input.payload_bytes,
            metadata_bytes: input.metadata_bytes,
            coalesced_count: 1,
            coalesce_closed: false,
            pinned: input.pinned,
            saved_marker: false,
        };
        self.nodes.insert(new_id, new_node);
        self.current_id = new_id;
        self.total_memory_bytes = self.total_memory_bytes.saturating_add(incoming_bytes);

        let report = self.enforce_limits(input.timestamp_ms)?;
        Ok((
            PushOutcome::Created {
                node_id: new_id,
                branched,
            },
            report,
        ))
    }

    pub fn undo(&mut self) -> Result<UndoNodeId, UndoHistoryError> {
        let current = self
            .nodes
            .get(&self.current_id)
            .ok_or(UndoHistoryError::NodeNotFound(self.current_id))?;
        let parent_id = current.parent.ok_or(UndoHistoryError::NoUndoTarget)?;
        let prev_id = self.current_id;
        if let Some(node) = self.nodes.get_mut(&prev_id) {
            node.coalesce_closed = true;
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.preferred_child = Some(prev_id);
        }
        self.current_id = parent_id;
        Ok(parent_id)
    }

    pub fn redo(&mut self) -> Result<UndoNodeId, UndoHistoryError> {
        let current = self
            .nodes
            .get(&self.current_id)
            .ok_or(UndoHistoryError::NodeNotFound(self.current_id))?;
        let next_id = current
            .preferred_child
            .filter(|id| current.children.contains(id))
            .or_else(|| current.children.last().copied())
            .ok_or(UndoHistoryError::NoRedoTarget)?;
        self.current_id = next_id;
        Ok(next_id)
    }

    pub fn redo_branch(&mut self, child_id: UndoNodeId) -> Result<UndoNodeId, UndoHistoryError> {
        let parent_id = self.current_id;
        let current = self
            .nodes
            .get(&parent_id)
            .ok_or(UndoHistoryError::NodeNotFound(parent_id))?;
        if !current.children.contains(&child_id) {
            return Err(UndoHistoryError::NotDirectChild {
                parent: parent_id,
                child: child_id,
            });
        }
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.preferred_child = Some(child_id);
        }
        self.current_id = child_id;
        Ok(child_id)
    }

    pub fn jump_to(&mut self, target_id: UndoNodeId) -> Result<UndoNodeId, UndoHistoryError> {
        if !self.nodes.contains_key(&target_id) {
            return Err(UndoHistoryError::NodeNotFound(target_id));
        }
        self.close_coalesce_barrier();
        let mut cursor = target_id;
        while let Some(parent_id) = self.nodes.get(&cursor).and_then(|n| n.parent) {
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.preferred_child = Some(cursor);
            }
            cursor = parent_id;
        }
        self.current_id = target_id;
        Ok(target_id)
    }

    pub fn set_pinned(
        &mut self,
        node_id: UndoNodeId,
        pinned: bool,
    ) -> Result<(), UndoHistoryError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(UndoHistoryError::NodeNotFound(node_id))?;
        node.pinned = pinned;
        Ok(())
    }

    pub fn mark_saved(&mut self, node_id: UndoNodeId) -> Result<(), UndoHistoryError> {
        if !self.nodes.contains_key(&node_id) {
            return Err(UndoHistoryError::NodeNotFound(node_id));
        }
        if let Some(old_saved) = self.saved_id
            && let Some(node) = self.nodes.get_mut(&old_saved)
        {
            node.saved_marker = false;
        }
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.saved_marker = true;
        }
        self.saved_id = Some(node_id);
        Ok(())
    }

    pub fn list_inactive_branches(&self) -> Vec<BranchDescriptor> {
        let active_path = self.active_path_set();
        let mut result = Vec::new();
        for node in self.nodes.values() {
            if !node.children.is_empty() || active_path.contains(&node.id) {
                continue;
            }
            if let Some(desc) = self.describe_inactive_branch(node.id, &active_path) {
                result.push(desc);
            }
        }
        result.sort_by_key(|b| (b.last_updated_ms, b.tip_node_id));
        result
    }

    pub fn enforce_limits(&mut self, now_ms: u64) -> Result<PruneReport, UndoHistoryError> {
        let mut removed_nodes = Vec::new();
        let mut removed_branches = 0usize;
        let mut compressed_root_nodes = 0usize;
        let mut reclaimed_bytes = 0usize;

        match self.policy.branch_retention {
            BranchRetentionPolicy::KeepAll => {}
            BranchRetentionPolicy::LinearizeDiscardAlternatives => {
                let mut candidates = self.list_inactive_branches();
                candidates.sort_by_key(|b| (b.last_updated_ms, b.tip_node_id));
                for branch in candidates {
                    if self.is_branch_protected(&branch, false) {
                        continue;
                    }
                    let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                    if !nodes.is_empty() {
                        removed_branches = removed_branches.saturating_add(1);
                        reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                        removed_nodes.extend(nodes);
                    }
                }
            }
            BranchRetentionPolicy::PruneInactiveAfterMs { max_age_ms } => {
                let candidates = self.list_inactive_branches();
                for branch in candidates {
                    let age = now_ms.saturating_sub(branch.last_updated_ms);
                    if age <= max_age_ms || self.is_branch_protected(&branch, true) {
                        continue;
                    }
                    let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                    if !nodes.is_empty() {
                        removed_branches = removed_branches.saturating_add(1);
                        reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                        removed_nodes.extend(nodes);
                    }
                }
            }
            BranchRetentionPolicy::KeepRecentPerBranch {
                max_inactive_branches,
            } => {
                let mut candidates = self.list_inactive_branches();
                if candidates.len() > max_inactive_branches {
                    let excess = candidates.len() - max_inactive_branches;
                    candidates.sort_by_key(|b| (b.last_updated_ms, b.tip_node_id));
                    for branch in candidates.into_iter().take(excess) {
                        if self.is_branch_protected(&branch, false) {
                            continue;
                        }
                        let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                        if !nodes.is_empty() {
                            removed_branches = removed_branches.saturating_add(1);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                        }
                    }
                }
            }
            BranchRetentionPolicy::KeepPinnedAndRecent {
                max_inactive_branches,
            } => {
                let mut unpinned: Vec<BranchDescriptor> = self
                    .list_inactive_branches()
                    .into_iter()
                    .filter(|b| !self.is_branch_protected(b, true))
                    .collect();
                if unpinned.len() > max_inactive_branches {
                    let excess = unpinned.len() - max_inactive_branches;
                    unpinned.sort_by_key(|b| (b.last_updated_ms, b.tip_node_id));
                    for branch in unpinned.into_iter().take(excess) {
                        let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                        if !nodes.is_empty() {
                            removed_branches = removed_branches.saturating_add(1);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                        }
                    }
                }
            }
        }

        while self.nodes.len() > self.policy.max_total_nodes
            || self.total_memory_bytes > self.policy.max_memory_bytes
        {
            if self.policy.eviction_policy == MemoryEvictionPolicy::FailOnOverBudget {
                if self.total_memory_bytes > self.policy.max_memory_bytes {
                    return Err(UndoHistoryError::MemoryLimitExceeded {
                        current_bytes: self.total_memory_bytes,
                        limit_bytes: self.policy.max_memory_bytes,
                    });
                }
                return Err(UndoHistoryError::NodeLimitExceeded {
                    current_nodes: self.nodes.len(),
                    limit_nodes: self.policy.max_total_nodes,
                });
            }

            let made_progress = match self.policy.eviction_policy {
                MemoryEvictionPolicy::OldestInactiveBranchFirst => {
                    if let Some(branch) = self.pick_oldest_evictable_branch() {
                        let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                        if !nodes.is_empty() {
                            removed_branches = removed_branches.saturating_add(1);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                            true
                        } else {
                            false
                        }
                    } else {
                        let (nodes, bytes) = self.compress_root_prefix(1)?;
                        if !nodes.is_empty() {
                            compressed_root_nodes =
                                compressed_root_nodes.saturating_add(nodes.len());
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                            true
                        } else {
                            false
                        }
                    }
                }
                MemoryEvictionPolicy::LargestInactiveBranchFirst => {
                    if let Some(branch) = self.pick_largest_evictable_branch() {
                        let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                        if !nodes.is_empty() {
                            removed_branches = removed_branches.saturating_add(1);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                            true
                        } else {
                            false
                        }
                    } else {
                        let (nodes, bytes) = self.compress_root_prefix(1)?;
                        if !nodes.is_empty() {
                            compressed_root_nodes =
                                compressed_root_nodes.saturating_add(nodes.len());
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                            true
                        } else {
                            false
                        }
                    }
                }
                MemoryEvictionPolicy::OldestRootPrefixCompress => {
                    let (nodes, bytes) = self.compress_root_prefix(1)?;
                    if !nodes.is_empty() {
                        compressed_root_nodes = compressed_root_nodes.saturating_add(nodes.len());
                        reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                        removed_nodes.extend(nodes);
                        true
                    } else if let Some(branch) = self.pick_oldest_evictable_branch() {
                        let (nodes, bytes) = self.remove_inactive_branch(branch.tip_node_id);
                        if !nodes.is_empty() {
                            removed_branches = removed_branches.saturating_add(1);
                            reclaimed_bytes = reclaimed_bytes.saturating_add(bytes);
                            removed_nodes.extend(nodes);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                }
                MemoryEvictionPolicy::FailOnOverBudget => false,
            };

            if !made_progress {
                let required_bytes = self
                    .total_memory_bytes
                    .saturating_sub(self.policy.max_memory_bytes);
                return Err(UndoHistoryError::CannotEvictProtectedNode {
                    required_bytes,
                    remaining_bytes: self.total_memory_bytes,
                });
            }
        }

        let within_budget = self.total_memory_bytes <= self.policy.max_memory_bytes
            && self.nodes.len() <= self.policy.max_total_nodes;

        Ok(PruneReport {
            removed_nodes,
            removed_branches,
            compressed_root_nodes,
            reclaimed_bytes,
            final_memory_bytes: self.total_memory_bytes,
            final_node_count: self.nodes.len(),
            within_budget,
        })
    }

    pub fn verify_integrity(&self) -> Result<(), UndoHistoryError> {
        if !self.nodes.contains_key(&self.root_id) {
            return Err(UndoHistoryError::CorruptedTree("缺少根节点".to_owned()));
        }
        if !self.nodes.contains_key(&self.current_id) {
            return Err(UndoHistoryError::CorruptedTree("当前节点不存在".to_owned()));
        }
        if let Some(root) = self.nodes.get(&self.root_id)
            && root.parent.is_some()
        {
            return Err(UndoHistoryError::CorruptedTree(
                "根节点不应存在父节点".to_owned(),
            ));
        }
        if let Some(saved_id) = self.saved_id {
            let saved = self
                .nodes
                .get(&saved_id)
                .ok_or_else(|| UndoHistoryError::CorruptedTree("保存基准节点不存在".to_owned()))?;
            if !saved.saved_marker {
                return Err(UndoHistoryError::CorruptedTree(
                    "保存基准标记不一致".to_owned(),
                ));
            }
        }

        let mut visited = BTreeSet::new();
        let mut stack = vec![self.root_id];
        let mut computed_bytes = 0usize;
        while let Some(id) = stack.pop() {
            if !visited.insert(id) {
                return Err(UndoHistoryError::CorruptedTree(
                    "历史树中检测到环路或重复引用".to_owned(),
                ));
            }
            let node = self
                .nodes
                .get(&id)
                .ok_or_else(|| UndoHistoryError::CorruptedTree("子节点引用悬空".to_owned()))?;
            computed_bytes = computed_bytes.saturating_add(node.total_bytes());
            if let Some(preferred) = node.preferred_child
                && !node.children.contains(&preferred)
            {
                return Err(UndoHistoryError::CorruptedTree(
                    "首选重做子节点不在子列表中".to_owned(),
                ));
            }
            for &child_id in &node.children {
                let child = self.nodes.get(&child_id).ok_or_else(|| {
                    UndoHistoryError::CorruptedTree("子列表包含不存在的节点".to_owned())
                })?;
                if child.parent != Some(id) {
                    return Err(UndoHistoryError::CorruptedTree(
                        "父子双向引用不一致".to_owned(),
                    ));
                }
                stack.push(child_id);
            }
        }

        if visited.len() != self.nodes.len() {
            return Err(UndoHistoryError::CorruptedTree(
                "存在不可达的孤儿节点".to_owned(),
            ));
        }
        if computed_bytes != self.total_memory_bytes {
            return Err(UndoHistoryError::CorruptedTree(
                "累计内存字节统计与实际节点总和不一致".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn summary(&self) -> UndoHistorySummary {
        let mut total_branches = 0usize;
        let mut pinned_count = 0usize;
        let mut max_depth_seen = 0usize;
        for node in self.nodes.values() {
            if node.children.is_empty() {
                total_branches = total_branches.saturating_add(1);
                if let Ok(d) = self.depth_of(node.id)
                    && d > max_depth_seen
                {
                    max_depth_seen = d;
                }
            }
            if node.pinned {
                pinned_count = pinned_count.saturating_add(1);
            }
        }
        let active_depth = self.depth_of(self.current_id).unwrap_or(0);
        let current = self.nodes.get(&self.current_id);
        let can_undo = current.and_then(|n| n.parent).is_some();
        let redo_branch_count = current.map(|n| n.children.len()).unwrap_or(0);
        let usage_pct = if self.policy.max_memory_bytes == 0 {
            100
        } else {
            let raw =
                (self.total_memory_bytes as u128 * 100) / (self.policy.max_memory_bytes as u128);
            raw.min(100) as u8
        };
        UndoHistorySummary {
            total_nodes: self.nodes.len(),
            total_branches,
            active_depth,
            max_depth_seen,
            current_node: self.current_id,
            root_node: self.root_id,
            saved_node: self.saved_id,
            pinned_count,
            total_memory_bytes: self.total_memory_bytes,
            memory_budget_bytes: self.policy.max_memory_bytes,
            memory_usage_percent: usage_pct,
            can_undo,
            can_redo: redo_branch_count > 0,
            redo_branch_count,
        }
    }

    fn can_coalesce_with(&self, current: &UndoNode, input: &UndoMutationInput) -> bool {
        if current.id == self.root_id
            || current.coalesce_closed
            || current.pinned
            || current.saved_marker
            || input.force_barrier
            || !current.children.is_empty()
            || !input.operation_kind.is_coalescible()
        {
            return false;
        }
        if current.scope_key.is_none() || current.scope_key != input.scope_key {
            return false;
        }
        if current.coalesced_count >= self.policy.max_coalesced_events {
            return false;
        }
        let idle_gap = input.timestamp_ms.saturating_sub(current.updated_at_ms);
        let span = input.timestamp_ms.saturating_sub(current.created_at_ms);
        idle_gap <= self.policy.coalesce_window_ms && span <= self.policy.max_coalesce_span_ms
    }

    fn depth_of(&self, node_id: UndoNodeId) -> Result<usize, UndoHistoryError> {
        let mut depth = 0usize;
        let mut cursor = node_id;
        let mut guard = 0usize;
        let max_steps = self.nodes.len().saturating_add(1);
        loop {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(UndoHistoryError::NodeNotFound(cursor))?;
            match node.parent {
                Some(parent_id) => {
                    depth = depth.saturating_add(1);
                    cursor = parent_id;
                    guard = guard.saturating_add(1);
                    if guard > max_steps {
                        return Err(UndoHistoryError::CorruptedTree(
                            "计算节点深度时检测到环路".to_owned(),
                        ));
                    }
                }
                None => return Ok(depth),
            }
        }
    }

    fn active_path_set(&self) -> BTreeSet<UndoNodeId> {
        let mut set = BTreeSet::new();
        let mut cursor = Some(self.current_id);
        while let Some(id) = cursor {
            if !set.insert(id) {
                break;
            }
            cursor = self.nodes.get(&id).and_then(|n| n.parent);
        }
        set
    }

    fn describe_inactive_branch(
        &self,
        tip_id: UndoNodeId,
        active_path: &BTreeSet<UndoNodeId>,
    ) -> Option<BranchDescriptor> {
        let tip = self.nodes.get(&tip_id)?;
        let mut cursor = tip_id;
        let mut last_updated_ms = tip.updated_at_ms;
        let mut unique_node_count = 0usize;
        let mut unique_bytes = 0usize;
        let mut contains_pinned = false;
        let mut contains_saved = false;

        while let Some(node) = self.nodes.get(&cursor) {
            if active_path.contains(&cursor) {
                return Some(BranchDescriptor {
                    tip_node_id: tip_id,
                    fork_node_id: cursor,
                    last_updated_ms,
                    unique_node_count,
                    unique_bytes,
                    contains_pinned,
                    contains_saved,
                });
            }
            if node.updated_at_ms > last_updated_ms {
                last_updated_ms = node.updated_at_ms;
            }
            unique_node_count = unique_node_count.saturating_add(1);
            unique_bytes = unique_bytes.saturating_add(node.total_bytes());
            contains_pinned |= node.pinned;
            contains_saved |= node.saved_marker;
            match node.parent {
                Some(parent_id) => {
                    cursor = parent_id;
                }
                None => break,
            }
        }
        None
    }

    fn is_branch_protected(&self, branch: &BranchDescriptor, respect_pins: bool) -> bool {
        (respect_pins && self.policy.preserve_pinned_nodes && branch.contains_pinned)
            || (self.policy.preserve_saved_baseline && branch.contains_saved)
    }

    fn pick_oldest_evictable_branch(&self) -> Option<BranchDescriptor> {
        let mut branches = self.list_inactive_branches();
        branches.sort_by_key(|b| (b.last_updated_ms, b.tip_node_id));
        branches
            .into_iter()
            .find(|b| !self.is_branch_protected(b, true))
    }

    fn pick_largest_evictable_branch(&self) -> Option<BranchDescriptor> {
        let mut branches: Vec<BranchDescriptor> = self
            .list_inactive_branches()
            .into_iter()
            .filter(|b| !self.is_branch_protected(b, true))
            .collect();
        branches.sort_by(|a, b| {
            b.unique_bytes
                .cmp(&a.unique_bytes)
                .then_with(|| a.last_updated_ms.cmp(&b.last_updated_ms))
                .then_with(|| a.tip_node_id.cmp(&b.tip_node_id))
        });
        branches.into_iter().next()
    }

    fn remove_inactive_branch(&mut self, tip_id: UndoNodeId) -> (Vec<UndoNodeId>, usize) {
        let active_path = self.active_path_set();
        let mut removed = Vec::new();
        let mut reclaimed = 0usize;
        let mut cursor = tip_id;

        loop {
            if active_path.contains(&cursor) {
                break;
            }
            let (parent_id, children_empty, bytes, pinned, saved) = match self.nodes.get(&cursor) {
                Some(node) => (
                    node.parent,
                    node.children.is_empty(),
                    node.total_bytes(),
                    node.pinned,
                    node.saved_marker,
                ),
                None => break,
            };
            if !children_empty
                || (self.policy.preserve_pinned_nodes && pinned)
                || (self.policy.preserve_saved_baseline && saved)
            {
                break;
            }
            if let Some(pid) = parent_id
                && let Some(parent) = self.nodes.get_mut(&pid)
            {
                parent.children.retain(|&id| id != cursor);
                if parent.preferred_child == Some(cursor) {
                    parent.preferred_child = parent.children.last().copied();
                }
            }
            self.nodes.remove(&cursor);
            self.total_memory_bytes = self.total_memory_bytes.saturating_sub(bytes);
            reclaimed = reclaimed.saturating_add(bytes);
            removed.push(cursor);
            match parent_id {
                Some(pid) => cursor = pid,
                None => break,
            }
        }
        (removed, reclaimed)
    }

    fn compress_root_prefix(
        &mut self,
        max_steps: usize,
    ) -> Result<(Vec<UndoNodeId>, usize), UndoHistoryError> {
        let mut removed = Vec::new();
        let mut reclaimed = 0usize;
        for _ in 0..max_steps {
            let root = self
                .nodes
                .get(&self.root_id)
                .ok_or(UndoHistoryError::NodeNotFound(self.root_id))?;
            if self.root_id == self.current_id || root.children.len() != 1 {
                break;
            }
            if (self.policy.preserve_pinned_nodes && root.pinned)
                || (self.policy.preserve_saved_baseline && root.saved_marker)
            {
                break;
            }
            let old_root_id = self.root_id;
            let new_root_id = root.children[0];
            let old_bytes = root.total_bytes();
            self.nodes.remove(&old_root_id);
            if let Some(new_root) = self.nodes.get_mut(&new_root_id) {
                new_root.parent = None;
                new_root.coalesce_closed = true;
            }
            self.root_id = new_root_id;
            self.total_memory_bytes = self.total_memory_bytes.saturating_sub(old_bytes);
            reclaimed = reclaimed.saturating_add(old_bytes);
            removed.push(old_root_id);
        }
        Ok((removed, reclaimed))
    }
}

#[cfg(test)]
mod tests;
