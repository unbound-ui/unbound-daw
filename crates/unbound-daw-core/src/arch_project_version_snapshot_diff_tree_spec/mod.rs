use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotId(pub u64);

impl SnapshotId {
    pub fn new(raw: u64) -> Result<Self, SnapshotDiffError> {
        if raw == 0 {
            return Err(SnapshotDiffError::InvalidSnapshotId { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(&self) -> u64 {
        self.0
    }
}

impl fmt::Display for SnapshotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "snap-{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NodeKind {
    ProjectRoot,
    ProjectMeta,
    TrackGroup,
    AudioTrack,
    MidiTrack,
    Clip,
    PluginSlot,
    AutomationLane,
    MixerBus,
    Marker,
}

impl NodeKind {
    pub fn code(&self) -> u8 {
        match self {
            Self::ProjectRoot => 1,
            Self::ProjectMeta => 2,
            Self::TrackGroup => 3,
            Self::AudioTrack => 4,
            Self::MidiTrack => 5,
            Self::Clip => 6,
            Self::PluginSlot => 7,
            Self::AutomationLane => 8,
            Self::MixerBus => 9,
            Self::Marker => 10,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ProjectRoot => "工程根节点",
            Self::ProjectMeta => "工程元数据",
            Self::TrackGroup => "轨道编组",
            Self::AudioTrack => "音频轨道",
            Self::MidiTrack => "MIDI轨道",
            Self::Clip => "片段",
            Self::PluginSlot => "插件槽位",
            Self::AutomationLane => "自动化包络",
            Self::MixerBus => "混音总线",
            Self::Marker => "时间标记",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChangeKind {
    Unchanged,
    Added,
    Removed,
    Modified,
    Moved,
    TypeChanged,
}

impl ChangeKind {
    pub fn code(&self) -> u8 {
        match self {
            Self::Unchanged => 0,
            Self::Added => 1,
            Self::Removed => 2,
            Self::Modified => 3,
            Self::Moved => 4,
            Self::TypeChanged => 5,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Unchanged => "未变更",
            Self::Added => "新增",
            Self::Removed => "删除",
            Self::Modified => "修改",
            Self::Moved => "移动",
            Self::TypeChanged => "类型变更",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffSeverity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl DiffSeverity {
    pub fn rank(&self) -> u8 {
        match self {
            Self::Info => 0,
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::Critical => 4,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Low => "低",
            Self::Medium => "中",
            Self::High => "高",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RollbackMode {
    FullRestore,
    BranchFromSnapshot,
    SelectiveSubtree,
}

impl RollbackMode {
    pub fn code(&self) -> u8 {
        match self {
            Self::FullRestore => 1,
            Self::BranchFromSnapshot => 2,
            Self::SelectiveSubtree => 3,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::FullRestore => "全量恢复",
            Self::BranchFromSnapshot => "快照分叉恢复",
            Self::SelectiveSubtree => "子树选择性恢复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditAction {
    SnapshotCreated,
    DiffComputed,
    RollbackPlanned,
    RollbackExecuted,
    RollbackRejected,
    RetentionPruned,
}

impl AuditAction {
    pub fn code(&self) -> u8 {
        match self {
            Self::SnapshotCreated => 1,
            Self::DiffComputed => 2,
            Self::RollbackPlanned => 3,
            Self::RollbackExecuted => 4,
            Self::RollbackRejected => 5,
            Self::RetentionPruned => 6,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SnapshotCreated => "创建快照",
            Self::DiffComputed => "计算差异树",
            Self::RollbackPlanned => "规划回滚",
            Self::RollbackExecuted => "执行回滚",
            Self::RollbackRejected => "拒绝回滚",
            Self::RetentionPruned => "保留策略清理",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PropertyValue {
    Bool(bool),
    Int(i64),
    FloatBits(u64),
    Text(String),
    BytesLen(u64),
}

impl PropertyValue {
    pub fn from_f64(value: f64) -> Result<Self, SnapshotDiffError> {
        if !value.is_finite() {
            return Err(SnapshotDiffError::NonFiniteFloat);
        }
        let normalized = if value == 0.0 { 0.0 } else { value };
        Ok(Self::FloatBits(normalized.to_bits()))
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::FloatBits(bits) => Some(f64::from_bits(*bits)),
            _ => None,
        }
    }

    fn feed_hash(&self, hasher: &mut FnvHasher) {
        match self {
            Self::Bool(v) => {
                hasher.write_u8(1);
                hasher.write_u8(u8::from(*v));
            }
            Self::Int(v) => {
                hasher.write_u8(2);
                hasher.write_i64(*v);
            }
            Self::FloatBits(bits) => {
                hasher.write_u8(3);
                hasher.write_u64(*bits);
            }
            Self::Text(text) => {
                hasher.write_u8(4);
                hasher.write_str(text);
            }
            Self::BytesLen(len) => {
                hasher.write_u8(5);
                hasher.write_u64(*len);
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotDiffError {
    InvalidSnapshotId {
        raw: u64,
    },
    InvalidEntityId {
        raw: u64,
    },
    InvalidPath {
        path: String,
    },
    EmptyField {
        field: String,
    },
    InvalidPolicy {
        reason: String,
    },
    SnapshotAlreadyExists {
        id: SnapshotId,
    },
    SnapshotNotFound {
        id: SnapshotId,
    },
    ParentSnapshotNotFound {
        parent_id: SnapshotId,
    },
    NodeAlreadyExists {
        path: String,
    },
    DuplicateEntityId {
        entity_id: u64,
        path: String,
    },
    MaxNodesExceeded {
        limit: usize,
        actual: usize,
    },
    MaxDepthExceeded {
        limit: usize,
        actual: usize,
    },
    MaxSnapshotsExceeded {
        limit: usize,
        actual: usize,
    },
    MaxAuditEntriesExceeded {
        limit: usize,
        actual: usize,
    },
    NonFiniteFloat,
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
    ChecksumMismatch {
        id: SnapshotId,
        expected: u64,
        actual: u64,
    },
    LineageCycleDetected {
        start_id: SnapshotId,
    },
    RollbackReasonRequired,
    ProtectedSnapshotOverwrite {
        id: SnapshotId,
    },
    SelectivePrefixRequired,
    SelectivePrefixNotFound {
        prefix: String,
    },
    TypeChangeDisallowed {
        path: String,
    },
    AuditChainBroken {
        seq: u64,
    },
}

impl SnapshotDiffError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSnapshotId { raw } => format!("无效的快照编号：{}", raw),
            Self::InvalidEntityId { raw } => format!("无效的节点实体编号：{}", raw),
            Self::InvalidPath { path } => format!("非法的规范路径：{}", path),
            Self::EmptyField { field } => format!("必填字段不能为空：{}", field),
            Self::InvalidPolicy { reason } => format!("快照差异策略无效：{}", reason),
            Self::SnapshotAlreadyExists { id } => format!("快照已存在：{}", id),
            Self::SnapshotNotFound { id } => format!("未找到指定快照：{}", id),
            Self::ParentSnapshotNotFound { parent_id } => {
                format!("未找到父级快照：{}", parent_id)
            }
            Self::NodeAlreadyExists { path } => format!("节点路径重复：{}", path),
            Self::DuplicateEntityId { entity_id, path } => {
                format!("实体编号重复：{}（路径：{}）", entity_id, path)
            }
            Self::MaxNodesExceeded { limit, actual } => {
                format!("单快照节点数量超出上限：上限 {}，实际 {}", limit, actual)
            }
            Self::MaxDepthExceeded { limit, actual } => {
                format!("节点路径深度超出上限：上限 {}，实际 {}", limit, actual)
            }
            Self::MaxSnapshotsExceeded { limit, actual } => {
                format!("快照数量超出上限：上限 {}，实际 {}", limit, actual)
            }
            Self::MaxAuditEntriesExceeded { limit, actual } => {
                format!("审计记录条数超出上限：上限 {}，实际 {}", limit, actual)
            }
            Self::NonFiniteFloat => "浮点属性值必须是有限数值".to_string(),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => format!(
                "时间戳必须单调不减：上一时刻 {}，当前时刻 {}",
                previous_ms, current_ms
            ),
            Self::ChecksumMismatch {
                id,
                expected,
                actual,
            } => format!(
                "快照 {} 校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                id, expected, actual
            ),
            Self::LineageCycleDetected { start_id } => {
                format!("快照谱系中检测到环路，起点：{}", start_id)
            }
            Self::RollbackReasonRequired => "当前策略要求回滚操作必须填写审计原因".to_string(),
            Self::ProtectedSnapshotOverwrite { id } => {
                format!("当前策略禁止覆写受保护快照：{}", id)
            }
            Self::SelectivePrefixRequired => "子树选择性恢复必须提供目标路径前缀".to_string(),
            Self::SelectivePrefixNotFound { prefix } => {
                format!("未在源或目标快照中找到子树前缀：{}", prefix)
            }
            Self::TypeChangeDisallowed { path } => {
                format!("当前策略禁止同路径节点类型变更：{}", path)
            }
            Self::AuditChainBroken { seq } => format!("审计哈希链在第 {} 条记录处断裂", seq),
        }
    }
}

impl fmt::Display for SnapshotDiffError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for SnapshotDiffError {}

struct FnvHasher {
    state: u64,
}

impl FnvHasher {
    fn new() -> Self {
        Self {
            state: 0xcbf29ce484222325,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(0x00000100000001b3);
    }

    fn write_u64(&mut self, value: u64) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_i64(&mut self, value: i64) {
        for b in value.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, value: &str) {
        self.write_u64(value.len() as u64);
        for b in value.as_bytes() {
            self.write_u8(*b);
        }
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

pub fn validate_canonical_path(path: &str, max_depth: usize) -> Result<usize, SnapshotDiffError> {
    if !path.starts_with('/') {
        return Err(SnapshotDiffError::InvalidPath {
            path: path.to_string(),
        });
    }
    if path == "/" {
        return Ok(0);
    }
    if path.ends_with('/') {
        return Err(SnapshotDiffError::InvalidPath {
            path: path.to_string(),
        });
    }
    let rest = &path[1..];
    let mut depth = 0usize;
    for seg in rest.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(SnapshotDiffError::InvalidPath {
                path: path.to_string(),
            });
        }
        if seg.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err(SnapshotDiffError::InvalidPath {
                path: path.to_string(),
            });
        }
        depth = depth.saturating_add(1);
    }
    if depth > max_depth {
        return Err(SnapshotDiffError::MaxDepthExceeded {
            limit: max_depth,
            actual: depth,
        });
    }
    Ok(depth)
}

fn path_matches_prefix(path: &str, prefix: &str) -> bool {
    if prefix == "/" {
        return true;
    }
    if path == prefix {
        return true;
    }
    if let Some(rest) = path.strip_prefix(prefix) {
        return rest.starts_with('/');
    }
    false
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotNode {
    pub entity_id: u64,
    pub path: String,
    pub kind: NodeKind,
    pub properties: BTreeMap<String, PropertyValue>,
}

impl SnapshotNode {
    pub fn new(
        entity_id: u64,
        path: impl Into<String>,
        kind: NodeKind,
    ) -> Result<Self, SnapshotDiffError> {
        if entity_id == 0 {
            return Err(SnapshotDiffError::InvalidEntityId { raw: entity_id });
        }
        let path_str = path.into();
        let _ = validate_canonical_path(&path_str, 64)?;
        Ok(Self {
            entity_id,
            path: path_str,
            kind,
            properties: BTreeMap::new(),
        })
    }

    pub fn with_property(
        mut self,
        key: impl Into<String>,
        value: PropertyValue,
    ) -> Result<Self, SnapshotDiffError> {
        let key_str = key.into();
        if key_str.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "property_key".to_string(),
            });
        }
        self.properties.insert(key_str, value);
        Ok(self)
    }

    pub fn content_hash(&self) -> u64 {
        let mut hasher = FnvHasher::new();
        hasher.write_u64(self.entity_id);
        hasher.write_str(&self.path);
        hasher.write_u8(self.kind.code());
        hasher.write_u64(self.properties.len() as u64);
        for (k, v) in &self.properties {
            hasher.write_str(k);
            v.feed_hash(&mut hasher);
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSnapshot {
    pub id: SnapshotId,
    pub parent_id: Option<SnapshotId>,
    pub label: String,
    pub author: String,
    pub created_at_ms: u64,
    pub is_protected: bool,
    pub nodes: BTreeMap<String, SnapshotNode>,
    pub content_hash: u64,
}

impl ProjectSnapshot {
    pub fn build(
        id: SnapshotId,
        parent_id: Option<SnapshotId>,
        label: impl Into<String>,
        author: impl Into<String>,
        created_at_ms: u64,
        is_protected: bool,
        nodes: Vec<SnapshotNode>,
        policy: &SnapshotDiffPolicy,
    ) -> Result<Self, SnapshotDiffError> {
        policy.validate()?;
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "label".to_string(),
            });
        }
        let author_str = author.into();
        if author_str.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "author".to_string(),
            });
        }
        if nodes.len() > policy.max_nodes_per_snapshot {
            return Err(SnapshotDiffError::MaxNodesExceeded {
                limit: policy.max_nodes_per_snapshot,
                actual: nodes.len(),
            });
        }
        let mut node_map = BTreeMap::new();
        let mut entity_ids = BTreeSet::new();
        for node in nodes {
            let _ = validate_canonical_path(&node.path, policy.max_path_depth)?;
            if node.entity_id == 0 {
                return Err(SnapshotDiffError::InvalidEntityId {
                    raw: node.entity_id,
                });
            }
            if node_map.contains_key(&node.path) {
                return Err(SnapshotDiffError::NodeAlreadyExists { path: node.path });
            }
            if !entity_ids.insert(node.entity_id) {
                return Err(SnapshotDiffError::DuplicateEntityId {
                    entity_id: node.entity_id,
                    path: node.path,
                });
            }
            node_map.insert(node.path.clone(), node);
        }
        let mut snapshot = Self {
            id,
            parent_id,
            label: label_str,
            author: author_str,
            created_at_ms,
            is_protected,
            nodes: node_map,
            content_hash: 0,
        };
        snapshot.content_hash = snapshot.compute_hash();
        Ok(snapshot)
    }

    pub fn compute_hash(&self) -> u64 {
        let mut hasher = FnvHasher::new();
        hasher.write_u64(self.id.value());
        match &self.parent_id {
            Some(pid) => {
                hasher.write_u8(1);
                hasher.write_u64(pid.value());
            }
            None => hasher.write_u8(0),
        }
        hasher.write_str(&self.label);
        hasher.write_str(&self.author);
        hasher.write_u64(self.created_at_ms);
        hasher.write_u8(u8::from(self.is_protected));
        hasher.write_u64(self.nodes.len() as u64);
        for (path, node) in &self.nodes {
            hasher.write_str(path);
            hasher.write_u64(node.content_hash());
        }
        hasher.finish()
    }

    pub fn verify_hash(&self) -> Result<(), SnapshotDiffError> {
        let actual = self.compute_hash();
        if actual != self.content_hash {
            return Err(SnapshotDiffError::ChecksumMismatch {
                id: self.id.clone(),
                expected: self.content_hash,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffPolicy {
    pub max_snapshots: usize,
    pub max_nodes_per_snapshot: usize,
    pub max_path_depth: usize,
    pub max_audit_entries: usize,
    pub protect_tagged_from_rollback_overwrite: bool,
    pub require_reason_for_rollback: bool,
    pub allow_type_change_merge: bool,
    pub critical_node_kinds: BTreeSet<NodeKind>,
}

impl SnapshotDiffPolicy {
    pub fn validate(&self) -> Result<(), SnapshotDiffError> {
        if self.max_snapshots == 0 {
            return Err(SnapshotDiffError::InvalidPolicy {
                reason: "最大快照数量必须大于零".to_string(),
            });
        }
        if self.max_nodes_per_snapshot == 0 {
            return Err(SnapshotDiffError::InvalidPolicy {
                reason: "单快照最大节点数量必须大于零".to_string(),
            });
        }
        if self.max_path_depth == 0 || self.max_path_depth > 64 {
            return Err(SnapshotDiffError::InvalidPolicy {
                reason: "最大路径深度必须在 1 到 64 之间".to_string(),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(SnapshotDiffError::InvalidPolicy {
                reason: "审计日志最大条数必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

pub fn standard_studio_policy() -> SnapshotDiffPolicy {
    let mut critical = BTreeSet::new();
    critical.insert(NodeKind::ProjectRoot);
    critical.insert(NodeKind::AudioTrack);
    critical.insert(NodeKind::MidiTrack);
    critical.insert(NodeKind::MixerBus);
    SnapshotDiffPolicy {
        max_snapshots: 256,
        max_nodes_per_snapshot: 4096,
        max_path_depth: 16,
        max_audit_entries: 4096,
        protect_tagged_from_rollback_overwrite: true,
        require_reason_for_rollback: true,
        allow_type_change_merge: false,
        critical_node_kinds: critical,
    }
}

pub fn strict_mastering_policy() -> SnapshotDiffPolicy {
    let mut critical = BTreeSet::new();
    critical.insert(NodeKind::ProjectRoot);
    critical.insert(NodeKind::ProjectMeta);
    critical.insert(NodeKind::AudioTrack);
    critical.insert(NodeKind::MidiTrack);
    critical.insert(NodeKind::PluginSlot);
    critical.insert(NodeKind::AutomationLane);
    critical.insert(NodeKind::MixerBus);
    SnapshotDiffPolicy {
        max_snapshots: 512,
        max_nodes_per_snapshot: 8192,
        max_path_depth: 24,
        max_audit_entries: 8192,
        protect_tagged_from_rollback_overwrite: true,
        require_reason_for_rollback: true,
        allow_type_change_merge: false,
        critical_node_kinds: critical,
    }
}

pub fn compact_draft_policy() -> SnapshotDiffPolicy {
    let mut critical = BTreeSet::new();
    critical.insert(NodeKind::ProjectRoot);
    SnapshotDiffPolicy {
        max_snapshots: 32,
        max_nodes_per_snapshot: 512,
        max_path_depth: 12,
        max_audit_entries: 512,
        protect_tagged_from_rollback_overwrite: false,
        require_reason_for_rollback: false,
        allow_type_change_merge: true,
        critical_node_kinds: critical,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyDiff {
    pub key: String,
    pub before: Option<PropertyValue>,
    pub after: Option<PropertyValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffNode {
    pub entity_id: u64,
    pub path: String,
    pub previous_path: Option<String>,
    pub change: ChangeKind,
    pub severity: DiffSeverity,
    pub before_kind: Option<NodeKind>,
    pub after_kind: Option<NodeKind>,
    pub property_diffs: BTreeMap<String, PropertyDiff>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffSummary {
    pub total_nodes: usize,
    pub unchanged_count: usize,
    pub added_count: usize,
    pub removed_count: usize,
    pub modified_count: usize,
    pub moved_count: usize,
    pub type_changed_count: usize,
    pub changed_properties_count: usize,
    pub max_severity: DiffSeverity,
    pub severity_counts: BTreeMap<DiffSeverity, usize>,
    pub is_identical: bool,
    pub diff_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiffTree {
    pub base_id: SnapshotId,
    pub target_id: SnapshotId,
    pub nodes: BTreeMap<String, DiffNode>,
    pub summary: DiffSummary,
}

impl SnapshotDiffTree {
    pub fn filter_by_severity(&self, min_severity: DiffSeverity) -> Vec<&DiffNode> {
        self.nodes
            .values()
            .filter(|n| n.severity.rank() >= min_severity.rank())
            .collect()
    }

    pub fn filter_by_prefix(&self, prefix: &str) -> Vec<&DiffNode> {
        self.nodes
            .values()
            .filter(|n| {
                path_matches_prefix(&n.path, prefix)
                    || n.previous_path
                        .as_deref()
                        .map(|p| path_matches_prefix(p, prefix))
                        .unwrap_or(false)
            })
            .collect()
    }

    pub fn changed_nodes(&self) -> Vec<&DiffNode> {
        self.nodes
            .values()
            .filter(|n| n.change != ChangeKind::Unchanged)
            .collect()
    }
}

fn diff_properties(
    before: &BTreeMap<String, PropertyValue>,
    after: &BTreeMap<String, PropertyValue>,
) -> BTreeMap<String, PropertyDiff> {
    let mut keys = BTreeSet::new();
    for k in before.keys() {
        keys.insert(k.as_str());
    }
    for k in after.keys() {
        keys.insert(k.as_str());
    }
    let mut diffs = BTreeMap::new();
    for key in keys {
        let bv = before.get(key);
        let av = after.get(key);
        if bv != av {
            diffs.insert(
                key.to_string(),
                PropertyDiff {
                    key: key.to_string(),
                    before: bv.cloned(),
                    after: av.cloned(),
                },
            );
        }
    }
    diffs
}

fn evaluate_severity(
    change: ChangeKind,
    before_kind: Option<NodeKind>,
    after_kind: Option<NodeKind>,
    prop_count: usize,
    policy: &SnapshotDiffPolicy,
) -> DiffSeverity {
    let involves_critical = before_kind
        .map(|k| policy.critical_node_kinds.contains(&k))
        .unwrap_or(false)
        || after_kind
            .map(|k| policy.critical_node_kinds.contains(&k))
            .unwrap_or(false);
    match change {
        ChangeKind::Unchanged => DiffSeverity::Info,
        ChangeKind::Added => {
            if involves_critical {
                DiffSeverity::Medium
            } else {
                DiffSeverity::Low
            }
        }
        ChangeKind::Removed => {
            if involves_critical {
                DiffSeverity::Critical
            } else {
                DiffSeverity::High
            }
        }
        ChangeKind::TypeChanged => {
            if involves_critical {
                DiffSeverity::Critical
            } else {
                DiffSeverity::High
            }
        }
        ChangeKind::Moved => {
            if involves_critical {
                DiffSeverity::High
            } else {
                DiffSeverity::Medium
            }
        }
        ChangeKind::Modified => {
            if involves_critical && prop_count > 0 {
                DiffSeverity::Medium
            } else {
                DiffSeverity::Low
            }
        }
    }
}

pub fn compute_diff(
    base: &ProjectSnapshot,
    target: &ProjectSnapshot,
    policy: &SnapshotDiffPolicy,
) -> Result<SnapshotDiffTree, SnapshotDiffError> {
    policy.validate()?;
    base.verify_hash()?;
    target.verify_hash()?;

    let mut base_only_by_entity: BTreeMap<u64, &SnapshotNode> = BTreeMap::new();
    let mut target_only_by_entity: BTreeMap<u64, &SnapshotNode> = BTreeMap::new();
    let mut all_paths = BTreeSet::new();

    for p in base.nodes.keys() {
        all_paths.insert(p.clone());
    }
    for p in target.nodes.keys() {
        all_paths.insert(p.clone());
    }

    let mut diff_nodes: BTreeMap<String, DiffNode> = BTreeMap::new();

    for path in &all_paths {
        match (base.nodes.get(path), target.nodes.get(path)) {
            (Some(bn), Some(tn)) => {
                if bn.kind != tn.kind {
                    if !policy.allow_type_change_merge {
                        return Err(SnapshotDiffError::TypeChangeDisallowed { path: path.clone() });
                    }
                    let prop_diffs = diff_properties(&bn.properties, &tn.properties);
                    let severity = evaluate_severity(
                        ChangeKind::TypeChanged,
                        Some(bn.kind),
                        Some(tn.kind),
                        prop_diffs.len(),
                        policy,
                    );
                    diff_nodes.insert(
                        path.clone(),
                        DiffNode {
                            entity_id: tn.entity_id,
                            path: path.clone(),
                            previous_path: None,
                            change: ChangeKind::TypeChanged,
                            severity,
                            before_kind: Some(bn.kind),
                            after_kind: Some(tn.kind),
                            property_diffs: prop_diffs,
                        },
                    );
                } else {
                    let prop_diffs = diff_properties(&bn.properties, &tn.properties);
                    let change = if prop_diffs.is_empty() && bn.entity_id == tn.entity_id {
                        ChangeKind::Unchanged
                    } else {
                        ChangeKind::Modified
                    };
                    let severity = evaluate_severity(
                        change,
                        Some(bn.kind),
                        Some(tn.kind),
                        prop_diffs.len(),
                        policy,
                    );
                    diff_nodes.insert(
                        path.clone(),
                        DiffNode {
                            entity_id: tn.entity_id,
                            path: path.clone(),
                            previous_path: None,
                            change,
                            severity,
                            before_kind: Some(bn.kind),
                            after_kind: Some(tn.kind),
                            property_diffs: prop_diffs,
                        },
                    );
                }
            }
            (Some(bn), None) => {
                base_only_by_entity.insert(bn.entity_id, bn);
            }
            (None, Some(tn)) => {
                target_only_by_entity.insert(tn.entity_id, tn);
            }
            (None, None) => {}
        }
    }

    let mut matched_entities = BTreeSet::new();
    for (eid, bn) in &base_only_by_entity {
        if let Some(tn) = target_only_by_entity.get(eid) {
            matched_entities.insert(*eid);
            let change = if bn.kind != tn.kind {
                if !policy.allow_type_change_merge {
                    return Err(SnapshotDiffError::TypeChangeDisallowed {
                        path: tn.path.clone(),
                    });
                }
                ChangeKind::TypeChanged
            } else {
                ChangeKind::Moved
            };
            let prop_diffs = diff_properties(&bn.properties, &tn.properties);
            let severity = evaluate_severity(
                change,
                Some(bn.kind),
                Some(tn.kind),
                prop_diffs.len(),
                policy,
            );
            diff_nodes.insert(
                tn.path.clone(),
                DiffNode {
                    entity_id: *eid,
                    path: tn.path.clone(),
                    previous_path: Some(bn.path.clone()),
                    change,
                    severity,
                    before_kind: Some(bn.kind),
                    after_kind: Some(tn.kind),
                    property_diffs: prop_diffs,
                },
            );
        }
    }

    for (eid, bn) in base_only_by_entity {
        if matched_entities.contains(&eid) {
            continue;
        }
        let mut prop_diffs = BTreeMap::new();
        for (k, v) in &bn.properties {
            prop_diffs.insert(
                k.clone(),
                PropertyDiff {
                    key: k.clone(),
                    before: Some(v.clone()),
                    after: None,
                },
            );
        }
        let severity = evaluate_severity(
            ChangeKind::Removed,
            Some(bn.kind),
            None,
            prop_diffs.len(),
            policy,
        );
        diff_nodes.insert(
            bn.path.clone(),
            DiffNode {
                entity_id: eid,
                path: bn.path.clone(),
                previous_path: None,
                change: ChangeKind::Removed,
                severity,
                before_kind: Some(bn.kind),
                after_kind: None,
                property_diffs: prop_diffs,
            },
        );
    }

    for (eid, tn) in target_only_by_entity {
        if matched_entities.contains(&eid) {
            continue;
        }
        let mut prop_diffs = BTreeMap::new();
        for (k, v) in &tn.properties {
            prop_diffs.insert(
                k.clone(),
                PropertyDiff {
                    key: k.clone(),
                    before: None,
                    after: Some(v.clone()),
                },
            );
        }
        let severity = evaluate_severity(
            ChangeKind::Added,
            None,
            Some(tn.kind),
            prop_diffs.len(),
            policy,
        );
        diff_nodes.insert(
            tn.path.clone(),
            DiffNode {
                entity_id: eid,
                path: tn.path.clone(),
                previous_path: None,
                change: ChangeKind::Added,
                severity,
                before_kind: None,
                after_kind: Some(tn.kind),
                property_diffs: prop_diffs,
            },
        );
    }

    let summary = summarize_diff(&base.id, &target.id, &diff_nodes);
    Ok(SnapshotDiffTree {
        base_id: base.id.clone(),
        target_id: target.id.clone(),
        nodes: diff_nodes,
        summary,
    })
}

fn summarize_diff(
    base_id: &SnapshotId,
    target_id: &SnapshotId,
    nodes: &BTreeMap<String, DiffNode>,
) -> DiffSummary {
    let mut unchanged_count = 0usize;
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut modified_count = 0usize;
    let mut moved_count = 0usize;
    let mut type_changed_count = 0usize;
    let mut changed_properties_count = 0usize;
    let mut max_severity = DiffSeverity::Info;
    let mut severity_counts: BTreeMap<DiffSeverity, usize> = BTreeMap::new();
    let mut hasher = FnvHasher::new();

    hasher.write_u64(base_id.value());
    hasher.write_u64(target_id.value());

    for (path, node) in nodes {
        match node.change {
            ChangeKind::Unchanged => unchanged_count += 1,
            ChangeKind::Added => added_count += 1,
            ChangeKind::Removed => removed_count += 1,
            ChangeKind::Modified => modified_count += 1,
            ChangeKind::Moved => moved_count += 1,
            ChangeKind::TypeChanged => type_changed_count += 1,
        }
        changed_properties_count += node.property_diffs.len();
        if node.severity.rank() > max_severity.rank() {
            max_severity = node.severity;
        }
        let count_entry = severity_counts.entry(node.severity).or_insert(0);
        *count_entry += 1;

        hasher.write_str(path);
        hasher.write_u8(node.change.code());
        hasher.write_u8(node.severity.rank());
        hasher.write_u64(node.entity_id);
        hasher.write_u64(node.property_diffs.len() as u64);
    }

    let is_identical = added_count == 0
        && removed_count == 0
        && modified_count == 0
        && moved_count == 0
        && type_changed_count == 0;

    DiffSummary {
        total_nodes: nodes.len(),
        unchanged_count,
        added_count,
        removed_count,
        modified_count,
        moved_count,
        type_changed_count,
        changed_properties_count,
        max_severity,
        severity_counts,
        is_identical,
        diff_fingerprint: hasher.finish(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackStep {
    pub order: usize,
    pub path: String,
    pub previous_path: Option<String>,
    pub action: ChangeKind,
    pub severity: DiffSeverity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackPlan {
    pub from_id: SnapshotId,
    pub to_id: SnapshotId,
    pub mode: RollbackMode,
    pub selective_prefix: Option<String>,
    pub reason: String,
    pub actor: String,
    pub risk_score: u64,
    pub steps: Vec<RollbackStep>,
    pub diff_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub action: AuditAction,
    pub actor: String,
    pub source_id: Option<SnapshotId>,
    pub target_id: Option<SnapshotId>,
    pub detail: String,
    pub prev_entry_hash: u64,
    pub entry_hash: u64,
}

impl AuditEntry {
    fn compute_hash(
        seq: u64,
        timestamp_ms: u64,
        action: AuditAction,
        actor: &str,
        source_id: &Option<SnapshotId>,
        target_id: &Option<SnapshotId>,
        detail: &str,
        prev_entry_hash: u64,
    ) -> u64 {
        let mut hasher = FnvHasher::new();
        hasher.write_u64(seq);
        hasher.write_u64(timestamp_ms);
        hasher.write_u8(action.code());
        hasher.write_str(actor);
        match source_id {
            Some(id) => {
                hasher.write_u8(1);
                hasher.write_u64(id.value());
            }
            None => hasher.write_u8(0),
        }
        match target_id {
            Some(id) => {
                hasher.write_u8(1);
                hasher.write_u64(id.value());
            }
            None => hasher.write_u8(0),
        }
        hasher.write_str(detail);
        hasher.write_u64(prev_entry_hash);
        hasher.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerIntegrityReport {
    pub snapshot_count: usize,
    pub audit_count: usize,
    pub protected_count: usize,
    pub is_valid: bool,
    pub head_audit_hash: u64,
}

#[derive(Debug, Clone)]
pub struct SnapshotHistoryLedger {
    policy: SnapshotDiffPolicy,
    snapshots: BTreeMap<SnapshotId, ProjectSnapshot>,
    audit_log: Vec<AuditEntry>,
    last_timestamp_ms: u64,
    next_audit_seq: u64,
}

impl SnapshotHistoryLedger {
    pub fn new(policy: SnapshotDiffPolicy) -> Result<Self, SnapshotDiffError> {
        policy.validate()?;
        Ok(Self {
            policy,
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            last_timestamp_ms: 0,
            next_audit_seq: 1,
        })
    }

    pub fn policy(&self) -> &SnapshotDiffPolicy {
        &self.policy
    }

    pub fn snapshots(&self) -> &BTreeMap<SnapshotId, ProjectSnapshot> {
        &self.snapshots
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    fn append_audit(
        &mut self,
        timestamp_ms: u64,
        action: AuditAction,
        actor: &str,
        source_id: Option<SnapshotId>,
        target_id: Option<SnapshotId>,
        detail: String,
    ) -> Result<(), SnapshotDiffError> {
        if timestamp_ms < self.last_timestamp_ms {
            return Err(SnapshotDiffError::NonMonotonicTimestamp {
                previous_ms: self.last_timestamp_ms,
                current_ms: timestamp_ms,
            });
        }
        if self.audit_log.len() >= self.policy.max_audit_entries {
            return Err(SnapshotDiffError::MaxAuditEntriesExceeded {
                limit: self.policy.max_audit_entries,
                actual: self.audit_log.len() + 1,
            });
        }
        let prev_hash = self.audit_log.last().map(|e| e.entry_hash).unwrap_or(0);
        let seq = self.next_audit_seq;
        let entry_hash = AuditEntry::compute_hash(
            seq,
            timestamp_ms,
            action,
            actor,
            &source_id,
            &target_id,
            &detail,
            prev_hash,
        );
        self.audit_log.push(AuditEntry {
            seq,
            timestamp_ms,
            action,
            actor: actor.to_string(),
            source_id,
            target_id,
            detail,
            prev_entry_hash: prev_hash,
            entry_hash,
        });
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.last_timestamp_ms = timestamp_ms;
        Ok(())
    }

    pub fn record_snapshot(&mut self, snapshot: ProjectSnapshot) -> Result<(), SnapshotDiffError> {
        snapshot.verify_hash()?;
        if self.snapshots.contains_key(&snapshot.id) {
            return Err(SnapshotDiffError::SnapshotAlreadyExists { id: snapshot.id });
        }
        if self.snapshots.len() >= self.policy.max_snapshots {
            return Err(SnapshotDiffError::MaxSnapshotsExceeded {
                limit: self.policy.max_snapshots,
                actual: self.snapshots.len() + 1,
            });
        }
        if let Some(pid) = &snapshot.parent_id {
            if !self.snapshots.contains_key(pid) {
                return Err(SnapshotDiffError::ParentSnapshotNotFound {
                    parent_id: pid.clone(),
                });
            }
        }
        let id = snapshot.id.clone();
        let parent_id = snapshot.parent_id.clone();
        let ts = snapshot.created_at_ms;
        let author = snapshot.author.clone();
        let label = snapshot.label.clone();
        self.snapshots.insert(id.clone(), snapshot);
        self.append_audit(
            ts,
            AuditAction::SnapshotCreated,
            &author,
            parent_id,
            Some(id),
            format!("已写入快照：{}", label),
        )?;
        Ok(())
    }

    pub fn diff_snapshots(
        &mut self,
        base_id: &SnapshotId,
        target_id: &SnapshotId,
        actor: &str,
        timestamp_ms: u64,
    ) -> Result<SnapshotDiffTree, SnapshotDiffError> {
        if actor.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "actor".to_string(),
            });
        }
        let base =
            self.snapshots
                .get(base_id)
                .ok_or_else(|| SnapshotDiffError::SnapshotNotFound {
                    id: base_id.clone(),
                })?;
        let target =
            self.snapshots
                .get(target_id)
                .ok_or_else(|| SnapshotDiffError::SnapshotNotFound {
                    id: target_id.clone(),
                })?;
        let tree = compute_diff(base, target, &self.policy)?;
        let detail = format!(
            "差异节点总数 {}，变更属性 {}，指纹 {:#018x}",
            tree.changed_nodes().len(),
            tree.summary.changed_properties_count,
            tree.summary.diff_fingerprint
        );
        self.append_audit(
            timestamp_ms,
            AuditAction::DiffComputed,
            actor,
            Some(base_id.clone()),
            Some(target_id.clone()),
            detail,
        )?;
        Ok(tree)
    }

    pub fn plan_rollback(
        &mut self,
        from_id: &SnapshotId,
        to_id: &SnapshotId,
        mode: RollbackMode,
        selective_prefix: Option<&str>,
        reason: &str,
        actor: &str,
        timestamp_ms: u64,
    ) -> Result<RollbackPlan, SnapshotDiffError> {
        if actor.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "actor".to_string(),
            });
        }
        if self.policy.require_reason_for_rollback && reason.trim().is_empty() {
            let _ = self.append_audit(
                timestamp_ms,
                AuditAction::RollbackRejected,
                actor,
                Some(from_id.clone()),
                Some(to_id.clone()),
                "回滚缺少必填审计原因".to_string(),
            );
            return Err(SnapshotDiffError::RollbackReasonRequired);
        }
        let from_snap =
            self.snapshots
                .get(from_id)
                .ok_or_else(|| SnapshotDiffError::SnapshotNotFound {
                    id: from_id.clone(),
                })?;
        let to_snap = self
            .snapshots
            .get(to_id)
            .ok_or_else(|| SnapshotDiffError::SnapshotNotFound { id: to_id.clone() })?;

        if mode == RollbackMode::FullRestore
            && from_snap.is_protected
            && self.policy.protect_tagged_from_rollback_overwrite
        {
            let _ = self.append_audit(
                timestamp_ms,
                AuditAction::RollbackRejected,
                actor,
                Some(from_id.clone()),
                Some(to_id.clone()),
                "受保护快照禁止全量覆写".to_string(),
            );
            return Err(SnapshotDiffError::ProtectedSnapshotOverwrite {
                id: from_id.clone(),
            });
        }

        let validated_prefix = if mode == RollbackMode::SelectiveSubtree {
            let raw_prefix = selective_prefix.ok_or(SnapshotDiffError::SelectivePrefixRequired)?;
            let _ = validate_canonical_path(raw_prefix, self.policy.max_path_depth)?;
            let exists_in_from = from_snap
                .nodes
                .keys()
                .any(|p| path_matches_prefix(p, raw_prefix));
            let exists_in_to = to_snap
                .nodes
                .keys()
                .any(|p| path_matches_prefix(p, raw_prefix));
            if !exists_in_from && !exists_in_to {
                return Err(SnapshotDiffError::SelectivePrefixNotFound {
                    prefix: raw_prefix.to_string(),
                });
            }
            Some(raw_prefix.to_string())
        } else {
            None
        };

        let diff = compute_diff(from_snap, to_snap, &self.policy)?;
        let mut candidate_nodes: Vec<&DiffNode> = match &validated_prefix {
            Some(prefix) => diff
                .filter_by_prefix(prefix)
                .into_iter()
                .filter(|n| n.change != ChangeKind::Unchanged)
                .collect(),
            None => diff.changed_nodes(),
        };

        candidate_nodes.sort_by(|a, b| {
            let phase_a = step_phase(a.change);
            let phase_b = step_phase(b.change);
            phase_a
                .cmp(&phase_b)
                .then_with(|| match a.change {
                    ChangeKind::Removed => b.path.len().cmp(&a.path.len()),
                    _ => a.path.len().cmp(&b.path.len()),
                })
                .then_with(|| a.path.cmp(&b.path))
        });

        let mut risk_score = 0u64;
        let mut steps = Vec::with_capacity(candidate_nodes.len());
        for (idx, node) in candidate_nodes.into_iter().enumerate() {
            risk_score = risk_score.saturating_add(match node.severity {
                DiffSeverity::Info => 0,
                DiffSeverity::Low => 1,
                DiffSeverity::Medium => 3,
                DiffSeverity::High => 7,
                DiffSeverity::Critical => 15,
            });
            steps.push(RollbackStep {
                order: idx + 1,
                path: node.path.clone(),
                previous_path: node.previous_path.clone(),
                action: node.change,
                severity: node.severity,
            });
        }

        let plan = RollbackPlan {
            from_id: from_id.clone(),
            to_id: to_id.clone(),
            mode,
            selective_prefix: validated_prefix,
            reason: reason.to_string(),
            actor: actor.to_string(),
            risk_score,
            steps,
            diff_fingerprint: diff.summary.diff_fingerprint,
        };

        self.append_audit(
            timestamp_ms,
            AuditAction::RollbackPlanned,
            actor,
            Some(from_id.clone()),
            Some(to_id.clone()),
            format!(
                "模式：{}，步骤数：{}，风险分：{}",
                mode.label_zh(),
                plan.steps.len(),
                plan.risk_score
            ),
        )?;
        Ok(plan)
    }

    pub fn execute_rollback(
        &mut self,
        plan: &RollbackPlan,
        new_snapshot_id: SnapshotId,
        new_label: impl Into<String>,
        timestamp_ms: u64,
    ) -> Result<ProjectSnapshot, SnapshotDiffError> {
        if self.snapshots.contains_key(&new_snapshot_id) {
            return Err(SnapshotDiffError::SnapshotAlreadyExists {
                id: new_snapshot_id,
            });
        }
        let from_snap = self.snapshots.get(&plan.from_id).ok_or_else(|| {
            SnapshotDiffError::SnapshotNotFound {
                id: plan.from_id.clone(),
            }
        })?;
        let to_snap =
            self.snapshots
                .get(&plan.to_id)
                .ok_or_else(|| SnapshotDiffError::SnapshotNotFound {
                    id: plan.to_id.clone(),
                })?;
        from_snap.verify_hash()?;
        to_snap.verify_hash()?;

        let mut merged_nodes = BTreeMap::new();
        match plan.mode {
            RollbackMode::FullRestore | RollbackMode::BranchFromSnapshot => {
                for (p, node) in &to_snap.nodes {
                    merged_nodes.insert(p.clone(), node.clone());
                }
            }
            RollbackMode::SelectiveSubtree => {
                let prefix = plan
                    .selective_prefix
                    .as_deref()
                    .ok_or(SnapshotDiffError::SelectivePrefixRequired)?;
                for (p, node) in &from_snap.nodes {
                    if !path_matches_prefix(p, prefix) {
                        merged_nodes.insert(p.clone(), node.clone());
                    }
                }
                for (p, node) in &to_snap.nodes {
                    if path_matches_prefix(p, prefix) {
                        merged_nodes.insert(p.clone(), node.clone());
                    }
                }
            }
        }

        let nodes_vec: Vec<SnapshotNode> = merged_nodes.into_values().collect();
        let parent_for_new = match plan.mode {
            RollbackMode::BranchFromSnapshot => Some(plan.to_id.clone()),
            RollbackMode::FullRestore | RollbackMode::SelectiveSubtree => {
                Some(plan.from_id.clone())
            }
        };

        let new_snap = ProjectSnapshot::build(
            new_snapshot_id.clone(),
            parent_for_new,
            new_label,
            plan.actor.clone(),
            timestamp_ms,
            false,
            nodes_vec,
            &self.policy,
        )?;
        self.snapshots
            .insert(new_snapshot_id.clone(), new_snap.clone());
        self.append_audit(
            timestamp_ms,
            AuditAction::RollbackExecuted,
            &plan.actor,
            Some(plan.from_id.clone()),
            Some(new_snapshot_id),
            format!("回滚完成，目标参考：{}，原因：{}", plan.to_id, plan.reason),
        )?;
        Ok(new_snap)
    }

    pub fn prune_unprotected(
        &mut self,
        keep_latest: usize,
        actor: &str,
        timestamp_ms: u64,
    ) -> Result<Vec<SnapshotId>, SnapshotDiffError> {
        if actor.trim().is_empty() {
            return Err(SnapshotDiffError::EmptyField {
                field: "actor".to_string(),
            });
        }
        let mut unprotected_ids: Vec<(u64, SnapshotId)> = self
            .snapshots
            .values()
            .filter(|s| !s.is_protected)
            .map(|s| (s.created_at_ms, s.id.clone()))
            .collect();
        unprotected_ids.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        let mut removed = Vec::new();
        if unprotected_ids.len() > keep_latest {
            let remove_count = unprotected_ids.len() - keep_latest;
            for (_, id) in unprotected_ids.into_iter().take(remove_count) {
                self.snapshots.remove(&id);
                removed.push(id);
            }
        }
        self.append_audit(
            timestamp_ms,
            AuditAction::RetentionPruned,
            actor,
            None,
            None,
            format!("已清理未受保护快照 {} 个", removed.len()),
        )?;
        Ok(removed)
    }

    pub fn audit_integrity(&self) -> Result<LedgerIntegrityReport, SnapshotDiffError> {
        let mut protected_count = 0usize;
        for snap in self.snapshots.values() {
            snap.verify_hash()?;
            if snap.is_protected {
                protected_count += 1;
            }
            let mut visited = BTreeSet::new();
            let mut cursor = Some(snap.id.clone());
            while let Some(current_id) = cursor {
                if !visited.insert(current_id.clone()) {
                    return Err(SnapshotDiffError::LineageCycleDetected {
                        start_id: snap.id.clone(),
                    });
                }
                cursor = self
                    .snapshots
                    .get(&current_id)
                    .and_then(|s| s.parent_id.clone());
            }
        }

        let mut expected_prev = 0u64;
        for entry in &self.audit_log {
            if entry.prev_entry_hash != expected_prev {
                return Err(SnapshotDiffError::AuditChainBroken { seq: entry.seq });
            }
            let recomputed = AuditEntry::compute_hash(
                entry.seq,
                entry.timestamp_ms,
                entry.action,
                &entry.actor,
                &entry.source_id,
                &entry.target_id,
                &entry.detail,
                entry.prev_entry_hash,
            );
            if recomputed != entry.entry_hash {
                return Err(SnapshotDiffError::AuditChainBroken { seq: entry.seq });
            }
            expected_prev = entry.entry_hash;
        }

        Ok(LedgerIntegrityReport {
            snapshot_count: self.snapshots.len(),
            audit_count: self.audit_log.len(),
            protected_count,
            is_valid: true,
            head_audit_hash: expected_prev,
        })
    }
}

fn step_phase(change: ChangeKind) -> u8 {
    match change {
        ChangeKind::Removed => 0,
        ChangeKind::Moved => 1,
        ChangeKind::TypeChanged => 2,
        ChangeKind::Added => 3,
        ChangeKind::Modified => 4,
        ChangeKind::Unchanged => 5,
    }
}

#[cfg(test)]
mod tests;
