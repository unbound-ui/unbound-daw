use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoTreeError {
    InvalidConfig(String),
    NodeNotFound(u64),
    BranchNotFound(String),
    BranchAlreadyExists(String),
    CannotPruneRoot,
    CannotPruneCurrentHead(u64),
    CannotPrunePinnedNode(u64),
    CannotDeleteActiveBranch(String),
    CannotDeleteProtectedBranch(String),
    EmptyLabel,
    PayloadTooLarge {
        byte_size: u64,
        limit: u64,
    },
    ChecksumMismatch {
        node_id: u64,
        expected: u64,
        actual: u64,
    },
    EmptyDeltaSequence,
    ArithmeticOverflow(String),
    InvalidTimestampOrder {
        parent_ms: u64,
        child_ms: u64,
    },
    CorruptCheckpointChain(u64),
}

impl fmt::Display for UndoTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "撤销树配置无效：{}", msg),
            Self::NodeNotFound(id) => write!(f, "未找到历史节点：{}", id),
            Self::BranchNotFound(name) => write!(f, "未找到撤销分支：{}", name),
            Self::BranchAlreadyExists(name) => write!(f, "撤销分支已存在：{}", name),
            Self::CannotPruneRoot => write!(f, "不允许剪枝根节点"),
            Self::CannotPruneCurrentHead(id) => write!(f, "不允许剪枝当前头节点：{}", id),
            Self::CannotPrunePinnedNode(id) => write!(f, "不允许剪枝已固定节点：{}", id),
            Self::CannotDeleteActiveBranch(name) => write!(f, "不允许删除当前活跃分支：{}", name),
            Self::CannotDeleteProtectedBranch(name) => write!(f, "不允许删除受保护分支：{}", name),
            Self::EmptyLabel => write!(f, "名称或标签不能为空"),
            Self::PayloadTooLarge { byte_size, limit } => {
                write!(
                    f,
                    "快照体积超出预算：{} 字节 > 上限 {} 字节",
                    byte_size, limit
                )
            }
            Self::ChecksumMismatch {
                node_id,
                expected,
                actual,
            } => write!(
                f,
                "节点 {} 校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                node_id, expected, actual
            ),
            Self::EmptyDeltaSequence => write!(f, "增量操作序列不能为空"),
            Self::ArithmeticOverflow(op) => write!(f, "字节或计数运算发生溢出：{}", op),
            Self::InvalidTimestampOrder {
                parent_ms,
                child_ms,
            } => {
                write!(
                    f,
                    "时间戳顺序非法：父节点 {}ms > 子节点 {}ms",
                    parent_ms, child_ms
                )
            }
            Self::CorruptCheckpointChain(id) => write!(f, "关键帧检查点链损坏，断点节点：{}", id),
        }
    }
}

impl Error for UndoTreeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapshotKind {
    Delta,
    Keyframe,
    CompressedKeyframe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditDomain {
    Arrangement,
    Mixer,
    Automation,
    MidiNote,
    PluginParam,
    ProjectMeta,
}

impl EditDomain {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Arrangement => "编排时间线",
            Self::Mixer => "混音台",
            Self::Automation => "自动化包络",
            Self::MidiNote => "MIDI 音符",
            Self::PluginParam => "插件参数",
            Self::ProjectMeta => "工程元数据",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PrunePolicy {
    OldestUnpinnedLeafFirst,
    LargestSubtreeFirst,
    LowestImportanceFirst,
    InactiveBranchesFirst,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTreeConfig {
    pub max_memory_bytes: u64,
    pub max_nodes: usize,
    pub keyframe_interval: usize,
    pub max_delta_chain_len: usize,
    pub min_keep_depth_from_head: usize,
    pub preserve_saved_nodes: bool,
    pub preserve_named_branches: bool,
    pub compression_ratio_permille: u16,
    pub prune_policy: PrunePolicy,
}

impl Default for UndoTreeConfig {
    fn default() -> Self {
        Self {
            max_memory_bytes: 64 * 1024 * 1024,
            max_nodes: 4096,
            keyframe_interval: 16,
            max_delta_chain_len: 32,
            min_keep_depth_from_head: 2,
            preserve_saved_nodes: true,
            preserve_named_branches: true,
            compression_ratio_permille: 450,
            prune_policy: PrunePolicy::OldestUnpinnedLeafFirst,
        }
    }
}

impl UndoTreeConfig {
    pub fn validate(&self) -> Result<(), UndoTreeError> {
        if self.max_memory_bytes == 0 {
            return Err(UndoTreeError::InvalidConfig(
                "最大内存预算必须大于 0 字节".to_string(),
            ));
        }
        if self.max_nodes < 2 {
            return Err(UndoTreeError::InvalidConfig(
                "最大节点数至少为 2".to_string(),
            ));
        }
        if self.keyframe_interval == 0 {
            return Err(UndoTreeError::InvalidConfig(
                "关键帧间隔必须大于 0".to_string(),
            ));
        }
        if self.max_delta_chain_len < self.keyframe_interval {
            return Err(UndoTreeError::InvalidConfig(
                "最大增量链长度不得小于关键帧间隔".to_string(),
            ));
        }
        if self.compression_ratio_permille == 0 || self.compression_ratio_permille > 1000 {
            return Err(UndoTreeError::InvalidConfig(
                "压缩比千分值必须在 1 到 1000 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryNode {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub children: BTreeSet<u64>,
    pub depth: usize,
    pub domain: EditDomain,
    pub label: String,
    pub timestamp_ms: u64,
    pub snapshot_kind: SnapshotKind,
    pub raw_bytes: u64,
    pub stored_bytes: u64,
    pub delta_ops: u32,
    pub payload_checksum: u64,
    pub branch_tags: BTreeSet<String>,
    pub pinned: bool,
    pub saved_checkpoint: bool,
    pub importance_score: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoBranchRef {
    pub name: String,
    pub head_node_id: u64,
    pub created_at_ms: u64,
    pub last_accessed_ms: u64,
    pub protected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PruneReport {
    pub pruned_node_ids: Vec<u64>,
    pub reclaimed_bytes: u64,
    pub remaining_nodes: usize,
    pub remaining_bytes: u64,
    pub skipped_protected_nodes: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionReport {
    pub promoted_keyframes: Vec<u64>,
    pub compressed_keyframes: Vec<u64>,
    pub collapsed_delta_spans: usize,
    pub saved_bytes: u64,
    pub resulting_total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathResolution {
    pub target_node_id: u64,
    pub nearest_keyframe_id: u64,
    pub replay_delta_ids: Vec<u64>,
    pub estimated_replay_cost_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeHealthAudit {
    pub total_nodes: usize,
    pub total_branches: usize,
    pub active_head_id: u64,
    pub total_raw_bytes: u64,
    pub total_stored_bytes: u64,
    pub compression_saving_bytes: u64,
    pub keyframe_count: usize,
    pub max_delta_chain_observed: usize,
    pub orphan_count: usize,
    pub state_fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoHistoryTree {
    pub config: UndoTreeConfig,
    pub root_id: u64,
    pub current_head_id: u64,
    pub next_node_id: u64,
    pub nodes: BTreeMap<u64, HistoryNode>,
    pub branches: BTreeMap<String, UndoBranchRef>,
    pub active_branch: String,
    pub total_stored_bytes: u64,
    pub total_raw_bytes: u64,
}

fn fnv1a_step(mut state: u64, bytes: &[u8]) -> u64 {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        state ^= u64::from(*byte);
        state = state.wrapping_mul(prime);
    }
    state
}

pub fn compute_payload_checksum(
    node_id: u64,
    raw_bytes: u64,
    delta_ops: u32,
    payload_seed: u64,
) -> u64 {
    let mut state: u64 = 0xcbf2_9ce4_8422_2325;
    state = fnv1a_step(state, &node_id.to_le_bytes());
    state = fnv1a_step(state, &raw_bytes.to_le_bytes());
    state = fnv1a_step(state, &delta_ops.to_le_bytes());
    state = fnv1a_step(state, &payload_seed.to_le_bytes());
    state
}

fn estimate_compressed_bytes(raw_bytes: u64, ratio_permille: u16) -> u64 {
    if raw_bytes == 0 {
        return 0;
    }
    let scaled = u128::from(raw_bytes) * u128::from(ratio_permille);
    let rounded = (scaled + 999) / 1000;
    let clamped = rounded.max(1);
    u64::try_from(clamped).unwrap_or(raw_bytes)
}

impl UndoHistoryTree {
    pub fn new(
        config: UndoTreeConfig,
        root_label: &str,
        root_timestamp_ms: u64,
        root_raw_bytes: u64,
        root_payload_seed: u64,
    ) -> Result<Self, UndoTreeError> {
        config.validate()?;
        if root_label.trim().is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        if root_raw_bytes > config.max_memory_bytes {
            return Err(UndoTreeError::PayloadTooLarge {
                byte_size: root_raw_bytes,
                limit: config.max_memory_bytes,
            });
        }
        let root_id: u64 = 1;
        let main_branch_name = "main".to_string();
        let mut branch_tags = BTreeSet::new();
        branch_tags.insert(main_branch_name.clone());
        let root_checksum = compute_payload_checksum(root_id, root_raw_bytes, 0, root_payload_seed);
        let root_node = HistoryNode {
            id: root_id,
            parent_id: None,
            children: BTreeSet::new(),
            depth: 0,
            domain: EditDomain::ProjectMeta,
            label: root_label.trim().to_string(),
            timestamp_ms: root_timestamp_ms,
            snapshot_kind: SnapshotKind::Keyframe,
            raw_bytes: root_raw_bytes,
            stored_bytes: root_raw_bytes,
            delta_ops: 0,
            payload_checksum: root_checksum,
            branch_tags,
            pinned: true,
            saved_checkpoint: true,
            importance_score: u32::MAX,
        };
        let mut nodes = BTreeMap::new();
        nodes.insert(root_id, root_node);
        let mut branches = BTreeMap::new();
        branches.insert(
            main_branch_name.clone(),
            UndoBranchRef {
                name: main_branch_name.clone(),
                head_node_id: root_id,
                created_at_ms: root_timestamp_ms,
                last_accessed_ms: root_timestamp_ms,
                protected: true,
            },
        );
        Ok(Self {
            config,
            root_id,
            current_head_id: root_id,
            next_node_id: 2,
            nodes,
            branches,
            active_branch: main_branch_name,
            total_stored_bytes: root_raw_bytes,
            total_raw_bytes: root_raw_bytes,
        })
    }

    pub fn commit_edit(
        &mut self,
        domain: EditDomain,
        label: &str,
        timestamp_ms: u64,
        raw_bytes: u64,
        delta_ops: u32,
        payload_seed: u64,
        importance_score: u32,
    ) -> Result<u64, UndoTreeError> {
        if label.trim().is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        if delta_ops == 0 {
            return Err(UndoTreeError::EmptyDeltaSequence);
        }
        if raw_bytes > self.config.max_memory_bytes {
            return Err(UndoTreeError::PayloadTooLarge {
                byte_size: raw_bytes,
                limit: self.config.max_memory_bytes,
            });
        }
        let parent_id = self.current_head_id;
        let (parent_depth, parent_ts) = match self.nodes.get(&parent_id) {
            Some(node) => (node.depth, node.timestamp_ms),
            None => return Err(UndoTreeError::NodeNotFound(parent_id)),
        };
        if timestamp_ms < parent_ts {
            return Err(UndoTreeError::InvalidTimestampOrder {
                parent_ms: parent_ts,
                child_ms: timestamp_ms,
            });
        }
        let delta_chain = self.delta_distance_from_keyframe(parent_id)?;
        let snapshot_kind = if delta_chain.saturating_add(1) >= self.config.keyframe_interval {
            SnapshotKind::Keyframe
        } else {
            SnapshotKind::Delta
        };
        let node_id = self.next_node_id;
        self.next_node_id = self
            .next_node_id
            .checked_add(1)
            .ok_or_else(|| UndoTreeError::ArithmeticOverflow("节点标识递增".to_string()))?;
        let new_total_stored = self
            .total_stored_bytes
            .checked_add(raw_bytes)
            .ok_or_else(|| UndoTreeError::ArithmeticOverflow("总存储字节累加".to_string()))?;
        let new_total_raw = self
            .total_raw_bytes
            .checked_add(raw_bytes)
            .ok_or_else(|| UndoTreeError::ArithmeticOverflow("总原始字节累加".to_string()))?;
        let depth = parent_depth
            .checked_add(1)
            .ok_or_else(|| UndoTreeError::ArithmeticOverflow("节点深度递增".to_string()))?;
        let checksum = compute_payload_checksum(node_id, raw_bytes, delta_ops, payload_seed);
        let mut branch_tags = BTreeSet::new();
        branch_tags.insert(self.active_branch.clone());
        let node = HistoryNode {
            id: node_id,
            parent_id: Some(parent_id),
            children: BTreeSet::new(),
            depth,
            domain,
            label: label.trim().to_string(),
            timestamp_ms,
            snapshot_kind,
            raw_bytes,
            stored_bytes: raw_bytes,
            delta_ops,
            payload_checksum: checksum,
            branch_tags,
            pinned: false,
            saved_checkpoint: false,
            importance_score,
        };
        if let Some(parent) = self.nodes.get_mut(&parent_id) {
            parent.children.insert(node_id);
        }
        self.nodes.insert(node_id, node);
        self.current_head_id = node_id;
        self.total_stored_bytes = new_total_stored;
        self.total_raw_bytes = new_total_raw;
        if let Some(branch) = self.branches.get_mut(&self.active_branch) {
            branch.head_node_id = node_id;
            branch.last_accessed_ms = timestamp_ms;
        }
        Ok(node_id)
    }

    pub fn undo(&mut self) -> Result<u64, UndoTreeError> {
        let current = self
            .nodes
            .get(&self.current_head_id)
            .ok_or(UndoTreeError::NodeNotFound(self.current_head_id))?;
        let parent_id = current.parent_id.ok_or(UndoTreeError::CannotPruneRoot)?;
        self.current_head_id = parent_id;
        if let Some(branch) = self.branches.get_mut(&self.active_branch) {
            branch.head_node_id = parent_id;
        }
        Ok(parent_id)
    }

    pub fn redo(&mut self, child_id: Option<u64>) -> Result<u64, UndoTreeError> {
        let current = self
            .nodes
            .get(&self.current_head_id)
            .ok_or(UndoTreeError::NodeNotFound(self.current_head_id))?;
        let target_id = match child_id {
            Some(id) => {
                if !current.children.contains(&id) {
                    return Err(UndoTreeError::NodeNotFound(id));
                }
                id
            }
            None => *current
                .children
                .iter()
                .next_back()
                .ok_or(UndoTreeError::NodeNotFound(self.current_head_id))?,
        };
        self.current_head_id = target_id;
        if let Some(branch) = self.branches.get_mut(&self.active_branch) {
            branch.head_node_id = target_id;
        }
        Ok(target_id)
    }

    pub fn checkout_node(&mut self, node_id: u64) -> Result<PathResolution, UndoTreeError> {
        let resolution = self.resolve_replay_path(node_id)?;
        self.current_head_id = node_id;
        if let Some(branch) = self.branches.get_mut(&self.active_branch) {
            branch.head_node_id = node_id;
        }
        Ok(resolution)
    }

    pub fn create_branch(
        &mut self,
        name: &str,
        timestamp_ms: u64,
        protected: bool,
    ) -> Result<(), UndoTreeError> {
        let clean = name.trim();
        if clean.is_empty() {
            return Err(UndoTreeError::EmptyLabel);
        }
        if self.branches.contains_key(clean) {
            return Err(UndoTreeError::BranchAlreadyExists(clean.to_string()));
        }
        let head_id = self.current_head_id;
        if let Some(node) = self.nodes.get_mut(&head_id) {
            node.branch_tags.insert(clean.to_string());
        } else {
            return Err(UndoTreeError::NodeNotFound(head_id));
        }
        self.branches.insert(
            clean.to_string(),
            UndoBranchRef {
                name: clean.to_string(),
                head_node_id: head_id,
                created_at_ms: timestamp_ms,
                last_accessed_ms: timestamp_ms,
                protected,
            },
        );
        self.active_branch = clean.to_string();
        Ok(())
    }

    pub fn switch_branch(
        &mut self,
        name: &str,
        timestamp_ms: u64,
    ) -> Result<PathResolution, UndoTreeError> {
        let clean = name.trim();
        let target_head = match self.branches.get(clean) {
            Some(branch) => branch.head_node_id,
            None => return Err(UndoTreeError::BranchNotFound(clean.to_string())),
        };
        let resolution = self.resolve_replay_path(target_head)?;
        self.active_branch = clean.to_string();
        self.current_head_id = target_head;
        if let Some(branch) = self.branches.get_mut(clean) {
            branch.last_accessed_ms = branch.last_accessed_ms.max(timestamp_ms);
        }
        Ok(resolution)
    }

    pub fn delete_branch(&mut self, name: &str) -> Result<(), UndoTreeError> {
        let clean = name.trim();
        if self.active_branch == clean {
            return Err(UndoTreeError::CannotDeleteActiveBranch(clean.to_string()));
        }
        let head_id = match self.branches.get(clean) {
            Some(branch) => {
                if branch.protected {
                    return Err(UndoTreeError::CannotDeleteProtectedBranch(
                        clean.to_string(),
                    ));
                }
                branch.head_node_id
            }
            None => return Err(UndoTreeError::BranchNotFound(clean.to_string())),
        };
        self.branches.remove(clean);
        if let Some(node) = self.nodes.get_mut(&head_id) {
            node.branch_tags.remove(clean);
        }
        Ok(())
    }

    pub fn pin_node(&mut self, node_id: u64, pinned: bool) -> Result<(), UndoTreeError> {
        if node_id == self.root_id && !pinned {
            return Err(UndoTreeError::CannotPruneRoot);
        }
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(UndoTreeError::NodeNotFound(node_id))?;
        node.pinned = pinned;
        Ok(())
    }

    pub fn mark_saved_checkpoint(&mut self, node_id: u64) -> Result<(), UndoTreeError> {
        let node = self
            .nodes
            .get_mut(&node_id)
            .ok_or(UndoTreeError::NodeNotFound(node_id))?;
        node.saved_checkpoint = true;
        Ok(())
    }

    pub fn verify_node_checksum(
        &self,
        node_id: u64,
        payload_seed: u64,
    ) -> Result<(), UndoTreeError> {
        let node = self
            .nodes
            .get(&node_id)
            .ok_or(UndoTreeError::NodeNotFound(node_id))?;
        let actual =
            compute_payload_checksum(node.id, node.raw_bytes, node.delta_ops, payload_seed);
        if actual != node.payload_checksum {
            return Err(UndoTreeError::ChecksumMismatch {
                node_id,
                expected: node.payload_checksum,
                actual,
            });
        }
        Ok(())
    }

    pub fn lowest_common_ancestor(&self, a: u64, b: u64) -> Result<u64, UndoTreeError> {
        if !self.nodes.contains_key(&a) {
            return Err(UndoTreeError::NodeNotFound(a));
        }
        if !self.nodes.contains_key(&b) {
            return Err(UndoTreeError::NodeNotFound(b));
        }
        let mut ancestors = BTreeSet::new();
        let mut cursor = Some(a);
        while let Some(id) = cursor {
            ancestors.insert(id);
            cursor = self.nodes.get(&id).and_then(|n| n.parent_id);
        }
        let mut cursor_b = Some(b);
        while let Some(id) = cursor_b {
            if ancestors.contains(&id) {
                return Ok(id);
            }
            cursor_b = self.nodes.get(&id).and_then(|n| n.parent_id);
        }
        Err(UndoTreeError::CorruptCheckpointChain(b))
    }

    pub fn branch_diff_nodes(
        &self,
        base_branch: &str,
        target_branch: &str,
    ) -> Result<(u64, Vec<u64>, Vec<u64>), UndoTreeError> {
        let base_head = self
            .branches
            .get(base_branch)
            .ok_or_else(|| UndoTreeError::BranchNotFound(base_branch.to_string()))?
            .head_node_id;
        let target_head = self
            .branches
            .get(target_branch)
            .ok_or_else(|| UndoTreeError::BranchNotFound(target_branch.to_string()))?
            .head_node_id;
        let lca = self.lowest_common_ancestor(base_head, target_head)?;
        let base_only = self.collect_path_exclusive(lca, base_head)?;
        let target_only = self.collect_path_exclusive(lca, target_head)?;
        Ok((lca, base_only, target_only))
    }

    pub fn resolve_replay_path(
        &self,
        target_node_id: u64,
    ) -> Result<PathResolution, UndoTreeError> {
        if !self.nodes.contains_key(&target_node_id) {
            return Err(UndoTreeError::NodeNotFound(target_node_id));
        }
        let mut deltas = Vec::new();
        let mut cursor = target_node_id;
        let mut cost: u64 = 0;
        let mut steps: usize = 0;
        loop {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(UndoTreeError::CorruptCheckpointChain(cursor))?;
            cost = cost.saturating_add(node.stored_bytes);
            if matches!(
                node.snapshot_kind,
                SnapshotKind::Keyframe | SnapshotKind::CompressedKeyframe
            ) {
                deltas.reverse();
                return Ok(PathResolution {
                    target_node_id,
                    nearest_keyframe_id: cursor,
                    replay_delta_ids: deltas,
                    estimated_replay_cost_bytes: cost,
                });
            }
            deltas.push(cursor);
            steps = steps.saturating_add(1);
            if steps > self.nodes.len() {
                return Err(UndoTreeError::CorruptCheckpointChain(cursor));
            }
            match node.parent_id {
                Some(parent_id) => cursor = parent_id,
                None => return Err(UndoTreeError::CorruptCheckpointChain(cursor)),
            }
        }
    }

    pub fn compact_checkpoints(&mut self) -> Result<CompactionReport, UndoTreeError> {
        let ids: Vec<u64> = self.nodes.keys().copied().collect();
        let mut promoted_keyframes = Vec::new();
        let mut compressed_keyframes = Vec::new();
        let mut collapsed_delta_spans: usize = 0;
        let mut saved_bytes: u64 = 0;

        for id in &ids {
            let dist = self.delta_distance_from_keyframe(*id)?;
            if dist > self.config.max_delta_chain_len
                && let Some(node) = self.nodes.get_mut(id)
                && node.snapshot_kind == SnapshotKind::Delta
            {
                node.snapshot_kind = SnapshotKind::Keyframe;
                promoted_keyframes.push(*id);
                collapsed_delta_spans = collapsed_delta_spans.saturating_add(1);
            }
        }

        for id in ids {
            if id == self.current_head_id {
                continue;
            }
            let ratio = self.config.compression_ratio_permille;
            if let Some(node) = self.nodes.get_mut(&id)
                && node.snapshot_kind == SnapshotKind::Keyframe
            {
                let new_size = estimate_compressed_bytes(node.raw_bytes, ratio);
                if new_size < node.stored_bytes {
                    let delta = node.stored_bytes - new_size;
                    node.stored_bytes = new_size;
                    node.snapshot_kind = SnapshotKind::CompressedKeyframe;
                    self.total_stored_bytes = self.total_stored_bytes.saturating_sub(delta);
                    saved_bytes = saved_bytes.saturating_add(delta);
                    compressed_keyframes.push(id);
                }
            }
        }

        Ok(CompactionReport {
            promoted_keyframes,
            compressed_keyframes,
            collapsed_delta_spans,
            saved_bytes,
            resulting_total_bytes: self.total_stored_bytes,
        })
    }

    pub fn prune_to_budget(&mut self) -> Result<PruneReport, UndoTreeError> {
        let mut pruned_node_ids = Vec::new();
        let mut reclaimed_bytes: u64 = 0;
        let mut skipped_protected_nodes: usize = 0;

        let active_head_ancestors = self.collect_protected_ancestors();
        let protected_branch_heads: BTreeSet<u64> = self
            .branches
            .values()
            .filter(|b| b.protected || self.config.preserve_named_branches)
            .map(|b| b.head_node_id)
            .collect();

        loop {
            let over_memory = self.total_stored_bytes > self.config.max_memory_bytes;
            let over_nodes = self.nodes.len() > self.config.max_nodes;
            if !over_memory && !over_nodes {
                break;
            }

            let mut candidates = Vec::new();
            let mut local_skipped: usize = 0;
            for node in self.nodes.values() {
                if !node.children.is_empty() {
                    continue;
                }
                if node.id == self.root_id
                    || node.id == self.current_head_id
                    || node.pinned
                    || (self.config.preserve_saved_nodes && node.saved_checkpoint)
                    || active_head_ancestors.contains(&node.id)
                    || protected_branch_heads.contains(&node.id)
                {
                    local_skipped = local_skipped.saturating_add(1);
                    continue;
                }
                candidates.push(node.id);
            }
            skipped_protected_nodes = skipped_protected_nodes.max(local_skipped);

            if candidates.is_empty() {
                break;
            }

            let victim_id = self.select_prune_victim(&candidates);
            if let Some(removed) = self.nodes.remove(&victim_id) {
                if let Some(parent_id) = removed.parent_id
                    && let Some(parent) = self.nodes.get_mut(&parent_id)
                {
                    parent.children.remove(&victim_id);
                }
                self.total_stored_bytes =
                    self.total_stored_bytes.saturating_sub(removed.stored_bytes);
                self.total_raw_bytes = self.total_raw_bytes.saturating_sub(removed.raw_bytes);
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.stored_bytes);
                pruned_node_ids.push(victim_id);
            } else {
                break;
            }
        }

        let within_budget = self.total_stored_bytes <= self.config.max_memory_bytes
            && self.nodes.len() <= self.config.max_nodes;

        Ok(PruneReport {
            pruned_node_ids,
            reclaimed_bytes,
            remaining_nodes: self.nodes.len(),
            remaining_bytes: self.total_stored_bytes,
            skipped_protected_nodes,
            within_budget,
        })
    }

    pub fn audit_health(&self) -> Result<TreeHealthAudit, UndoTreeError> {
        let mut keyframe_count: usize = 0;
        let mut max_delta_chain_observed: usize = 0;
        let mut orphan_count: usize = 0;
        let mut fp: u64 = 0xcbf2_9ce4_8422_2325;

        for node in self.nodes.values() {
            if matches!(
                node.snapshot_kind,
                SnapshotKind::Keyframe | SnapshotKind::CompressedKeyframe
            ) {
                keyframe_count = keyframe_count.saturating_add(1);
            }
            let dist = self.delta_distance_from_keyframe(node.id)?;
            if dist > max_delta_chain_observed {
                max_delta_chain_observed = dist;
            }
            if node.id != self.root_id {
                match node.parent_id {
                    Some(pid) if self.nodes.contains_key(&pid) => {}
                    _ => orphan_count = orphan_count.saturating_add(1),
                }
            }
            fp = fnv1a_step(fp, &node.id.to_le_bytes());
            fp = fnv1a_step(fp, &node.stored_bytes.to_le_bytes());
            fp = fnv1a_step(fp, &node.payload_checksum.to_le_bytes());
        }

        let compression_saving_bytes = self.total_raw_bytes.saturating_sub(self.total_stored_bytes);

        Ok(TreeHealthAudit {
            total_nodes: self.nodes.len(),
            total_branches: self.branches.len(),
            active_head_id: self.current_head_id,
            total_raw_bytes: self.total_raw_bytes,
            total_stored_bytes: self.total_stored_bytes,
            compression_saving_bytes,
            keyframe_count,
            max_delta_chain_observed,
            orphan_count,
            state_fingerprint_fnv1a64: fp,
        })
    }

    fn delta_distance_from_keyframe(&self, start_id: u64) -> Result<usize, UndoTreeError> {
        let mut cursor = start_id;
        let mut distance: usize = 0;
        loop {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(UndoTreeError::NodeNotFound(cursor))?;
            if matches!(
                node.snapshot_kind,
                SnapshotKind::Keyframe | SnapshotKind::CompressedKeyframe
            ) {
                return Ok(distance);
            }
            distance = distance.saturating_add(1);
            if distance > self.nodes.len() {
                return Err(UndoTreeError::CorruptCheckpointChain(cursor));
            }
            match node.parent_id {
                Some(pid) => cursor = pid,
                None => return Err(UndoTreeError::CorruptCheckpointChain(cursor)),
            }
        }
    }

    fn collect_path_exclusive(
        &self,
        ancestor_id: u64,
        leaf_id: u64,
    ) -> Result<Vec<u64>, UndoTreeError> {
        let mut path = Vec::new();
        let mut cursor = leaf_id;
        while cursor != ancestor_id {
            let node = self
                .nodes
                .get(&cursor)
                .ok_or(UndoTreeError::CorruptCheckpointChain(cursor))?;
            path.push(cursor);
            match node.parent_id {
                Some(pid) => cursor = pid,
                None => return Err(UndoTreeError::CorruptCheckpointChain(cursor)),
            }
        }
        path.reverse();
        Ok(path)
    }

    fn collect_protected_ancestors(&self) -> BTreeSet<u64> {
        let mut protected = BTreeSet::new();
        let mut cursor = Some(self.current_head_id);
        let mut depth_from_head: usize = 0;
        while let Some(id) = cursor {
            if depth_from_head <= self.config.min_keep_depth_from_head || id == self.root_id {
                protected.insert(id);
            }
            depth_from_head = depth_from_head.saturating_add(1);
            cursor = self.nodes.get(&id).and_then(|n| n.parent_id);
        }
        protected
    }

    fn select_prune_victim(&self, candidates: &[u64]) -> u64 {
        let mut best = candidates[0];
        for id in &candidates[1..] {
            let candidate_better = match self.config.prune_policy {
                PrunePolicy::OldestUnpinnedLeafFirst => {
                    let a = self.nodes.get(id);
                    let b = self.nodes.get(&best);
                    match (a, b) {
                        (Some(na), Some(nb)) => (na.timestamp_ms, na.id) < (nb.timestamp_ms, nb.id),
                        _ => false,
                    }
                }
                PrunePolicy::LargestSubtreeFirst => {
                    let a = self.nodes.get(id);
                    let b = self.nodes.get(&best);
                    match (a, b) {
                        (Some(na), Some(nb)) => {
                            (na.stored_bytes, std::cmp::Reverse(na.id))
                                > (nb.stored_bytes, std::cmp::Reverse(nb.id))
                        }
                        _ => false,
                    }
                }
                PrunePolicy::LowestImportanceFirst => {
                    let a = self.nodes.get(id);
                    let b = self.nodes.get(&best);
                    match (a, b) {
                        (Some(na), Some(nb)) => {
                            (na.importance_score, na.timestamp_ms, na.id)
                                < (nb.importance_score, nb.timestamp_ms, nb.id)
                        }
                        _ => false,
                    }
                }
                PrunePolicy::InactiveBranchesFirst => {
                    let a = self.nodes.get(id);
                    let b = self.nodes.get(&best);
                    match (a, b) {
                        (Some(na), Some(nb)) => {
                            let a_active = na.branch_tags.contains(&self.active_branch);
                            let b_active = nb.branch_tags.contains(&self.active_branch);
                            (a_active, na.timestamp_ms, na.id) < (b_active, nb.timestamp_ms, nb.id)
                        }
                        _ => false,
                    }
                }
            };
            if candidate_better {
                best = *id;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests;
