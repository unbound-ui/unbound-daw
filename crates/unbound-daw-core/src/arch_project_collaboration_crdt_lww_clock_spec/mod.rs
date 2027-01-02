use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_i64(hash: u64, value: i64) -> u64 {
    fnv1a_update(hash, &value.to_le_bytes())
}

fn fnv1a_update_str(mut hash: u64, value: &str) -> u64 {
    hash = fnv1a_update_u64(hash, value.len() as u64);
    fnv1a_update(hash, value.as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabError {
    EmptyProjectId,
    EmptyPeerId,
    InvalidFieldPath(String),
    ProjectIdMismatch { expected: String, actual: String },
    ClockDriftExceeded { drift_ms: u64, max_drift_ms: u64 },
    BatchTooLarge { count: usize, max: usize },
    FieldLimitExceeded { count: usize, max: usize },
    InvalidPolicy(String),
    RegisterNotFound(String),
    SequenceOverflow,
}

impl CollabError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyProjectId => "工程标识不能为空".to_string(),
            Self::EmptyPeerId => "协作节点标识不能为空".to_string(),
            Self::InvalidFieldPath(path) => format!("字段路径格式非法：{}", path),
            Self::ProjectIdMismatch { expected, actual } => {
                format!("工程标识不匹配：期望 {}，实际收到 {}", expected, actual)
            }
            Self::ClockDriftExceeded {
                drift_ms,
                max_drift_ms,
            } => format!(
                "逻辑时钟漂移超出上限：偏移 {} 毫秒，允许最大 {} 毫秒",
                drift_ms, max_drift_ms
            ),
            Self::BatchTooLarge { count, max } => {
                format!("批量操作数量超出上限：{} 条，允许最大 {} 条", count, max)
            }
            Self::FieldLimitExceeded { count, max } => {
                format!("工程字段总数超出上限：{} 项，允许最大 {} 项", count, max)
            }
            Self::InvalidPolicy(reason) => format!("合并策略配置无效：{}", reason),
            Self::RegisterNotFound(path) => format!("未找到目标字段寄存器：{}", path),
            Self::SequenceOverflow => "本地操作序号已达到最大值并发生溢出".to_string(),
        }
    }
}

impl fmt::Display for CollabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for CollabError {}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(String);

impl PeerId {
    pub fn new(raw: &str) -> Result<Self, CollabError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CollabError::EmptyPeerId);
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LamportTimestamp(u64);

impl LamportTimestamp {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }

    pub fn tick(self) -> Result<Self, CollabError> {
        self.0
            .checked_add(1)
            .map(Self)
            .ok_or(CollabError::SequenceOverflow)
    }

    pub fn observe(self, remote: Self) -> Result<Self, CollabError> {
        let base = if self.0 >= remote.0 { self.0 } else { remote.0 };
        base.checked_add(1)
            .map(Self)
            .ok_or(CollabError::SequenceOverflow)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HybridLogicalClock {
    pub physical_ms: u64,
    pub logical: u32,
    pub peer: PeerId,
}

impl HybridLogicalClock {
    pub fn new(physical_ms: u64, logical: u32, peer: PeerId) -> Self {
        Self {
            physical_ms,
            logical,
            peer,
        }
    }

    pub fn tick_local(
        &mut self,
        now_ms: u64,
        max_drift_ms: u64,
        reject_future_drift: bool,
    ) -> Result<Self, CollabError> {
        let next_phys = if now_ms > self.physical_ms {
            now_ms
        } else {
            self.physical_ms
        };
        let drift = next_phys.saturating_sub(now_ms);
        if reject_future_drift && drift > max_drift_ms {
            return Err(CollabError::ClockDriftExceeded {
                drift_ms: drift,
                max_drift_ms,
            });
        }
        if next_phys == self.physical_ms {
            let next_logical = self
                .logical
                .checked_add(1)
                .ok_or(CollabError::SequenceOverflow)?;
            self.logical = next_logical;
        } else {
            self.physical_ms = next_phys;
            self.logical = 0;
        }
        Ok(self.clone())
    }

    pub fn receive_remote(
        &mut self,
        remote: &Self,
        now_ms: u64,
        max_drift_ms: u64,
        reject_future_drift: bool,
    ) -> Result<Self, CollabError> {
        if reject_future_drift && remote.physical_ms > now_ms {
            let drift = remote.physical_ms - now_ms;
            if drift > max_drift_ms {
                return Err(CollabError::ClockDriftExceeded {
                    drift_ms: drift,
                    max_drift_ms,
                });
            }
        }
        let max_phys = self.physical_ms.max(remote.physical_ms).max(now_ms);
        let next_logical = if max_phys == self.physical_ms && max_phys == remote.physical_ms {
            self.logical
                .max(remote.logical)
                .checked_add(1)
                .ok_or(CollabError::SequenceOverflow)?
        } else if max_phys == self.physical_ms {
            self.logical
                .checked_add(1)
                .ok_or(CollabError::SequenceOverflow)?
        } else if max_phys == remote.physical_ms {
            remote
                .logical
                .checked_add(1)
                .ok_or(CollabError::SequenceOverflow)?
        } else {
            0
        };
        self.physical_ms = max_phys;
        self.logical = next_logical;
        Ok(self.clone())
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_update_u64(hash, self.physical_ms);
        hash = fnv1a_update_u64(hash, u64::from(self.logical));
        fnv1a_update_str(hash, self.peer.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId {
    pub clock: HybridLogicalClock,
    pub sequence: u64,
}

impl OperationId {
    pub fn new(clock: HybridLogicalClock, sequence: u64) -> Self {
        Self { clock, sequence }
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = self.clock.hash_into(hash);
        fnv1a_update_u64(hash, self.sequence)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorClock {
    entries: BTreeMap<PeerId, u64>,
}

impl VectorClock {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn get(&self, peer: &PeerId) -> u64 {
        self.entries.get(peer).copied().unwrap_or(0)
    }

    pub fn increment(&mut self, peer: &PeerId) -> Result<u64, CollabError> {
        let current = self.get(peer);
        let next = current
            .checked_add(1)
            .ok_or(CollabError::SequenceOverflow)?;
        self.entries.insert(peer.clone(), next);
        Ok(next)
    }

    pub fn merge(&mut self, other: &Self) {
        for (peer, &counter) in &other.entries {
            let entry = self.entries.entry(peer.clone()).or_insert(0);
            if counter > *entry {
                *entry = counter;
            }
        }
    }

    pub fn dominates(&self, other: &Self) -> bool {
        other
            .entries
            .iter()
            .all(|(peer, &counter)| self.get(peer) >= counter)
    }

    pub fn happens_before(&self, other: &Self) -> bool {
        if self == other {
            return false;
        }
        other.dominates(self)
    }

    pub fn is_concurrent_with(&self, other: &Self) -> bool {
        !self.dominates(other) && !other.dominates(self)
    }

    pub fn entries(&self) -> &BTreeMap<PeerId, u64> {
        &self.entries
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (peer, &counter) in &self.entries {
            hash = fnv1a_update_str(hash, peer.as_str());
            hash = fnv1a_update_u64(hash, counter);
        }
        hash
    }
}

impl Default for VectorClock {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FieldPath(String);

impl FieldPath {
    pub fn new(raw: &str) -> Result<Self, CollabError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CollabError::InvalidFieldPath(raw.to_string()));
        }
        for segment in trimmed.split('/') {
            if segment.is_empty() || segment.contains('\0') {
                return Err(CollabError::InvalidFieldPath(raw.to_string()));
            }
        }
        Ok(Self(trimmed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn root_segment(&self) -> &str {
        self.0.split('/').next().unwrap_or("")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabValue {
    Bool(bool),
    Integer(i64),
    FixedMilli(i64),
    Text(String),
    ByteList(Vec<u8>),
    EntityRef(String),
    Null,
}

impl CollabValue {
    pub fn kind_name_zh(&self) -> &'static str {
        match self {
            Self::Bool(_) => "布尔值",
            Self::Integer(_) => "整数",
            Self::FixedMilli(_) => "定点千分值",
            Self::Text(_) => "文本",
            Self::ByteList(_) => "字节序列",
            Self::EntityRef(_) => "实体引用",
            Self::Null => "空值",
        }
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        match self {
            Self::Bool(v) => {
                hash = fnv1a_update(hash, &[1, u8::from(*v)]);
                hash
            }
            Self::Integer(v) => {
                hash = fnv1a_update(hash, &[2]);
                fnv1a_update_i64(hash, *v)
            }
            Self::FixedMilli(v) => {
                hash = fnv1a_update(hash, &[3]);
                fnv1a_update_i64(hash, *v)
            }
            Self::Text(s) => {
                hash = fnv1a_update(hash, &[4]);
                fnv1a_update_str(hash, s)
            }
            Self::ByteList(bytes) => {
                hash = fnv1a_update(hash, &[5]);
                hash = fnv1a_update_u64(hash, bytes.len() as u64);
                fnv1a_update(hash, bytes)
            }
            Self::EntityRef(id) => {
                hash = fnv1a_update(hash, &[6]);
                fnv1a_update_str(hash, id)
            }
            Self::Null => fnv1a_update(hash, &[7]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieBreakPolicy {
    TombstoneWins,
    LiveValueWins,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePolicy {
    pub max_clock_drift_ms: u64,
    pub max_operations_per_batch: usize,
    pub max_fields_per_project: usize,
    pub tombstone_retention_ms: u64,
    pub tie_break: TieBreakPolicy,
    pub reject_future_drift: bool,
}

impl MergePolicy {
    pub fn validate(&self) -> Result<(), CollabError> {
        if self.max_operations_per_batch == 0 {
            return Err(CollabError::InvalidPolicy(
                "单批最大操作数必须大于 0".to_string(),
            ));
        }
        if self.max_fields_per_project == 0 {
            return Err(CollabError::InvalidPolicy(
                "工程最大字段数必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for MergePolicy {
    fn default() -> Self {
        Self {
            max_clock_drift_ms: 60_000,
            max_operations_per_batch: 4_096,
            max_fields_per_project: 100_000,
            tombstone_retention_ms: 300_000,
            tie_break: TieBreakPolicy::TombstoneWins,
            reject_future_drift: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LwwRegister {
    pub value: CollabValue,
    pub deleted: bool,
    pub clock: HybridLogicalClock,
    pub op_id: OperationId,
    pub last_author: PeerId,
    pub revision: u64,
}

impl LwwRegister {
    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = self.value.hash_into(hash);
        hash = fnv1a_update(hash, &[u8::from(self.deleted)]);
        hash = self.clock.hash_into(hash);
        hash = self.op_id.hash_into(hash);
        hash = fnv1a_update_str(hash, self.last_author.as_str());
        fnv1a_update_u64(hash, self.revision)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectMutation {
    pub project_id: String,
    pub op_id: OperationId,
    pub path: FieldPath,
    pub new_value: CollabValue,
    pub deleted: bool,
    pub author: PeerId,
    pub vector_clock: VectorClock,
    pub base_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionKind {
    NewFieldInserted,
    RemoteReplacedLocal,
    LocalRetainedRemoteStale,
    ConcurrentTieBrokenByPeer,
    ConcurrentTieBrokenByPolicy,
    DuplicateIgnored,
    TombstoneApplied,
    ResurrectedAfterTombstone,
}

impl ConflictResolutionKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NewFieldInserted => "新增字段",
            Self::RemoteReplacedLocal => "远端覆盖本地",
            Self::LocalRetainedRemoteStale => "保留本地（远端过期）",
            Self::ConcurrentTieBrokenByPeer => "并发同刻按节点标识裁决",
            Self::ConcurrentTieBrokenByPolicy => "并发同刻按墓碑策略裁决",
            Self::DuplicateIgnored => "忽略重复操作",
            Self::TombstoneApplied => "应用墓碑删除",
            Self::ResurrectedAfterTombstone => "墓碑后以更高时钟复活字段",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictRecord {
    pub path: FieldPath,
    pub winner_peer: PeerId,
    pub loser_peer: PeerId,
    pub winner_clock: HybridLogicalClock,
    pub loser_clock: HybridLogicalClock,
    pub resolution: ConflictResolutionKind,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeOutcome {
    pub applied_count: usize,
    pub ignored_count: usize,
    pub conflict_count: usize,
    pub tombstoned_count: usize,
    pub conflicts: Vec<ConflictRecord>,
    pub updated_paths: BTreeSet<FieldPath>,
    pub state_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabAuditReport {
    pub project_id: String,
    pub local_peer: PeerId,
    pub total_fields: usize,
    pub live_fields: usize,
    pub tombstone_fields: usize,
    pub tracked_peers: usize,
    pub recorded_conflicts: usize,
    pub seen_operations: usize,
    pub state_digest: u64,
    pub vector_digest: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCollabDocument {
    project_id: String,
    local_peer: PeerId,
    policy: MergePolicy,
    local_hlc: HybridLogicalClock,
    vector_clock: VectorClock,
    registers: BTreeMap<FieldPath, LwwRegister>,
    seen_ops: BTreeSet<OperationId>,
    peer_watermarks: BTreeMap<PeerId, u64>,
    conflict_log: Vec<ConflictRecord>,
    next_sequence: u64,
}

impl ProjectCollabDocument {
    pub fn new(
        project_id: &str,
        local_peer: PeerId,
        policy: MergePolicy,
        initial_physical_ms: u64,
    ) -> Result<Self, CollabError> {
        let trimmed_project = project_id.trim();
        if trimmed_project.is_empty() {
            return Err(CollabError::EmptyProjectId);
        }
        policy.validate()?;
        let local_hlc = HybridLogicalClock::new(initial_physical_ms, 0, local_peer.clone());
        Ok(Self {
            project_id: trimmed_project.to_string(),
            local_peer,
            policy,
            local_hlc,
            vector_clock: VectorClock::new(),
            registers: BTreeMap::new(),
            seen_ops: BTreeSet::new(),
            peer_watermarks: BTreeMap::new(),
            conflict_log: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }

    pub fn local_peer(&self) -> &PeerId {
        &self.local_peer
    }

    pub fn local_hlc(&self) -> &HybridLogicalClock {
        &self.local_hlc
    }

    pub fn vector_clock(&self) -> &VectorClock {
        &self.vector_clock
    }

    pub fn policy(&self) -> &MergePolicy {
        &self.policy
    }

    pub fn conflict_log(&self) -> &[ConflictRecord] {
        &self.conflict_log
    }

    pub fn set_field(
        &mut self,
        path: FieldPath,
        value: CollabValue,
        now_ms: u64,
    ) -> Result<ProjectMutation, CollabError> {
        self.apply_local_mutation(path, value, false, now_ms)
    }

    pub fn delete_field(
        &mut self,
        path: FieldPath,
        now_ms: u64,
    ) -> Result<ProjectMutation, CollabError> {
        self.apply_local_mutation(path, CollabValue::Null, true, now_ms)
    }

    fn apply_local_mutation(
        &mut self,
        path: FieldPath,
        value: CollabValue,
        deleted: bool,
        now_ms: u64,
    ) -> Result<ProjectMutation, CollabError> {
        if !self.registers.contains_key(&path)
            && self.registers.len() >= self.policy.max_fields_per_project
        {
            return Err(CollabError::FieldLimitExceeded {
                count: self.registers.len() + 1,
                max: self.policy.max_fields_per_project,
            });
        }
        let clock = self.local_hlc.tick_local(
            now_ms,
            self.policy.max_clock_drift_ms,
            self.policy.reject_future_drift,
        )?;
        let seq = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(CollabError::SequenceOverflow)?;
        let vc_val = self.vector_clock.increment(&self.local_peer)?;
        let op_id = OperationId::new(clock.clone(), seq);
        let base_revision = self.registers.get(&path).map(|r| r.revision).unwrap_or(0);
        let next_revision = base_revision
            .checked_add(1)
            .ok_or(CollabError::SequenceOverflow)?;
        let reg = LwwRegister {
            value: value.clone(),
            deleted,
            clock,
            op_id: op_id.clone(),
            last_author: self.local_peer.clone(),
            revision: next_revision,
        };
        self.registers.insert(path.clone(), reg);
        self.seen_ops.insert(op_id.clone());
        self.peer_watermarks.insert(self.local_peer.clone(), vc_val);
        Ok(ProjectMutation {
            project_id: self.project_id.clone(),
            op_id,
            path,
            new_value: value,
            deleted,
            author: self.local_peer.clone(),
            vector_clock: self.vector_clock.clone(),
            base_revision,
        })
    }

    pub fn apply_remote_mutation(
        &mut self,
        mutation: &ProjectMutation,
        now_ms: u64,
    ) -> Result<(ConflictResolutionKind, Option<ConflictRecord>), CollabError> {
        if mutation.project_id != self.project_id {
            return Err(CollabError::ProjectIdMismatch {
                expected: self.project_id.clone(),
                actual: mutation.project_id.clone(),
            });
        }
        if self.seen_ops.contains(&mutation.op_id) {
            return Ok((ConflictResolutionKind::DuplicateIgnored, None));
        }
        if !self.registers.contains_key(&mutation.path)
            && self.registers.len() >= self.policy.max_fields_per_project
        {
            return Err(CollabError::FieldLimitExceeded {
                count: self.registers.len() + 1,
                max: self.policy.max_fields_per_project,
            });
        }
        self.local_hlc.receive_remote(
            &mutation.op_id.clock,
            now_ms,
            self.policy.max_clock_drift_ms,
            self.policy.reject_future_drift,
        )?;
        self.seen_ops.insert(mutation.op_id.clone());
        self.vector_clock.merge(&mutation.vector_clock);
        let author_vc = mutation.vector_clock.get(&mutation.author);
        let wm_entry = self
            .peer_watermarks
            .entry(mutation.author.clone())
            .or_insert(0);
        if author_vc > *wm_entry {
            *wm_entry = author_vc;
        }
        let incoming = LwwRegister {
            value: mutation.new_value.clone(),
            deleted: mutation.deleted,
            clock: mutation.op_id.clock.clone(),
            op_id: mutation.op_id.clone(),
            last_author: mutation.author.clone(),
            revision: mutation.base_revision.saturating_add(1),
        };
        self.reconcile_register(&mutation.path, incoming)
    }

    fn reconcile_register(
        &mut self,
        path: &FieldPath,
        incoming: LwwRegister,
    ) -> Result<(ConflictResolutionKind, Option<ConflictRecord>), CollabError> {
        let Some(existing) = self.registers.get(path).cloned() else {
            let kind = if incoming.deleted {
                ConflictResolutionKind::TombstoneApplied
            } else {
                ConflictResolutionKind::NewFieldInserted
            };
            self.registers.insert(path.clone(), incoming);
            return Ok((kind, None));
        };

        let (remote_wins, resolution, reason_zh) =
            compare_registers(&existing, &incoming, self.policy.tie_break);

        let is_conflict =
            existing.last_author != incoming.last_author && existing.op_id != incoming.op_id;
        let record = if is_conflict {
            let (winner, loser) = if remote_wins {
                (&incoming, &existing)
            } else {
                (&existing, &incoming)
            };
            let rec = ConflictRecord {
                path: path.clone(),
                winner_peer: winner.last_author.clone(),
                loser_peer: loser.last_author.clone(),
                winner_clock: winner.clock.clone(),
                loser_clock: loser.clock.clone(),
                resolution,
                reason_zh,
            };
            self.conflict_log.push(rec.clone());
            Some(rec)
        } else {
            None
        };

        if remote_wins {
            self.registers.insert(path.clone(), incoming);
        }
        Ok((resolution, record))
    }

    pub fn apply_remote_batch(
        &mut self,
        mutations: &[ProjectMutation],
        now_ms: u64,
    ) -> Result<MergeOutcome, CollabError> {
        if mutations.len() > self.policy.max_operations_per_batch {
            return Err(CollabError::BatchTooLarge {
                count: mutations.len(),
                max: self.policy.max_operations_per_batch,
            });
        }
        let mut applied_count = 0usize;
        let mut ignored_count = 0usize;
        let mut conflict_count = 0usize;
        let mut tombstoned_count = 0usize;
        let mut conflicts = Vec::new();
        let mut updated_paths = BTreeSet::new();
        for mutation in mutations {
            let (kind, rec) = self.apply_remote_mutation(mutation, now_ms)?;
            match kind {
                ConflictResolutionKind::DuplicateIgnored
                | ConflictResolutionKind::LocalRetainedRemoteStale => {
                    ignored_count += 1;
                }
                ConflictResolutionKind::TombstoneApplied => {
                    applied_count += 1;
                    tombstoned_count += 1;
                    updated_paths.insert(mutation.path.clone());
                }
                ConflictResolutionKind::NewFieldInserted
                | ConflictResolutionKind::RemoteReplacedLocal
                | ConflictResolutionKind::ConcurrentTieBrokenByPeer
                | ConflictResolutionKind::ConcurrentTieBrokenByPolicy
                | ConflictResolutionKind::ResurrectedAfterTombstone => {
                    applied_count += 1;
                    updated_paths.insert(mutation.path.clone());
                }
            }
            if let Some(c) = rec {
                conflict_count += 1;
                conflicts.push(c);
            }
        }
        Ok(MergeOutcome {
            applied_count,
            ignored_count,
            conflict_count,
            tombstoned_count,
            conflicts,
            updated_paths,
            state_digest: self.state_digest(),
        })
    }

    pub fn merge_snapshot(
        &mut self,
        remote: &Self,
        now_ms: u64,
    ) -> Result<MergeOutcome, CollabError> {
        if remote.project_id != self.project_id {
            return Err(CollabError::ProjectIdMismatch {
                expected: self.project_id.clone(),
                actual: remote.project_id.clone(),
            });
        }
        self.local_hlc.receive_remote(
            &remote.local_hlc,
            now_ms,
            self.policy.max_clock_drift_ms,
            self.policy.reject_future_drift,
        )?;
        self.vector_clock.merge(&remote.vector_clock);
        for (peer, &wm) in &remote.peer_watermarks {
            let entry = self.peer_watermarks.entry(peer.clone()).or_insert(0);
            if wm > *entry {
                *entry = wm;
            }
        }
        for op in &remote.seen_ops {
            self.seen_ops.insert(op.clone());
        }
        let mut applied_count = 0usize;
        let mut ignored_count = 0usize;
        let mut conflict_count = 0usize;
        let mut tombstoned_count = 0usize;
        let mut conflicts = Vec::new();
        let mut updated_paths = BTreeSet::new();
        for (path, remote_reg) in &remote.registers {
            if !self.registers.contains_key(path)
                && self.registers.len() >= self.policy.max_fields_per_project
            {
                return Err(CollabError::FieldLimitExceeded {
                    count: self.registers.len() + 1,
                    max: self.policy.max_fields_per_project,
                });
            }
            let (kind, rec) = self.reconcile_register(path, remote_reg.clone())?;
            if let Some(c) = rec {
                conflict_count += 1;
                conflicts.push(c);
            }
            match kind {
                ConflictResolutionKind::DuplicateIgnored
                | ConflictResolutionKind::LocalRetainedRemoteStale => {
                    ignored_count += 1;
                }
                ConflictResolutionKind::TombstoneApplied => {
                    applied_count += 1;
                    tombstoned_count += 1;
                    updated_paths.insert(path.clone());
                }
                _ => {
                    applied_count += 1;
                    updated_paths.insert(path.clone());
                }
            }
        }
        Ok(MergeOutcome {
            applied_count,
            ignored_count,
            conflict_count,
            tombstoned_count,
            conflicts,
            updated_paths,
            state_digest: self.state_digest(),
        })
    }

    pub fn get_live_value(&self, path: &FieldPath) -> Option<&CollabValue> {
        self.registers
            .get(path)
            .and_then(|reg| if reg.deleted { None } else { Some(&reg.value) })
    }

    pub fn get_register(&self, path: &FieldPath) -> Result<&LwwRegister, CollabError> {
        self.registers
            .get(path)
            .ok_or_else(|| CollabError::RegisterNotFound(path.as_str().to_string()))
    }

    pub fn live_fields(&self) -> BTreeMap<FieldPath, CollabValue> {
        let mut out = BTreeMap::new();
        for (path, reg) in &self.registers {
            if !reg.deleted {
                out.insert(path.clone(), reg.value.clone());
            }
        }
        out
    }

    pub fn tombstone_paths(&self) -> BTreeSet<FieldPath> {
        let mut out = BTreeSet::new();
        for (path, reg) in &self.registers {
            if reg.deleted {
                out.insert(path.clone());
            }
        }
        out
    }

    pub fn gc_tombstones(&mut self, now_ms: u64) -> usize {
        let retention = self.policy.tombstone_retention_ms;
        let expired: Vec<FieldPath> = self
            .registers
            .iter()
            .filter(|(_, reg)| {
                reg.deleted && now_ms.saturating_sub(reg.clock.physical_ms) >= retention
            })
            .map(|(path, _)| path.clone())
            .collect();
        let count = expired.len();
        for path in expired {
            self.registers.remove(&path);
        }
        count
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_update_str(hash, &self.project_id);
        for (path, reg) in &self.registers {
            hash = fnv1a_update_str(hash, path.as_str());
            hash = reg.hash_into(hash);
        }
        hash
    }

    pub fn audit(&self) -> CollabAuditReport {
        let total_fields = self.registers.len();
        let tombstone_fields = self.registers.values().filter(|r| r.deleted).count();
        let live_fields = total_fields.saturating_sub(tombstone_fields);
        let tracked_peers = self.peer_watermarks.len();
        let recorded_conflicts = self.conflict_log.len();
        let seen_operations = self.seen_ops.len();
        let state_digest = self.state_digest();
        let vector_digest = self.vector_clock.digest_fnv1a64();
        let summary_zh = format!(
            "工程 {} 协作状态审计：总字段 {} 项（存活 {} 项，墓碑 {} 项），已追踪节点 {} 个，累计冲突裁决 {} 次，状态指纹 {:016x}",
            self.project_id,
            total_fields,
            live_fields,
            tombstone_fields,
            tracked_peers,
            recorded_conflicts,
            state_digest
        );
        CollabAuditReport {
            project_id: self.project_id.clone(),
            local_peer: self.local_peer.clone(),
            total_fields,
            live_fields,
            tombstone_fields,
            tracked_peers,
            recorded_conflicts,
            seen_operations,
            state_digest,
            vector_digest,
            summary_zh,
        }
    }
}

fn compare_registers(
    existing: &LwwRegister,
    incoming: &LwwRegister,
    tie_break: TieBreakPolicy,
) -> (bool, ConflictResolutionKind, String) {
    if incoming.op_id == existing.op_id {
        return (
            false,
            ConflictResolutionKind::DuplicateIgnored,
            "操作标识完全一致，忽略重复投递".to_string(),
        );
    }
    if incoming.clock.physical_ms != existing.clock.physical_ms {
        let remote_wins = incoming.clock.physical_ms > existing.clock.physical_ms;
        return classify_winner(existing, incoming, remote_wins, "按物理时间戳裁决");
    }
    if incoming.clock.logical != existing.clock.logical {
        let remote_wins = incoming.clock.logical > existing.clock.logical;
        return classify_winner(existing, incoming, remote_wins, "按逻辑计数器裁决");
    }
    if incoming.deleted != existing.deleted {
        let remote_wins = match tie_break {
            TieBreakPolicy::TombstoneWins => incoming.deleted,
            TieBreakPolicy::LiveValueWins => !incoming.deleted,
        };
        let detail = match tie_break {
            TieBreakPolicy::TombstoneWins => "并发同刻执行墓碑优先策略",
            TieBreakPolicy::LiveValueWins => "并发同刻执行存活值优先策略",
        };
        return (
            remote_wins,
            ConflictResolutionKind::ConcurrentTieBrokenByPolicy,
            detail.to_string(),
        );
    }
    if incoming.clock.peer != existing.clock.peer {
        let remote_wins = incoming.clock.peer > existing.clock.peer;
        return (
            remote_wins,
            ConflictResolutionKind::ConcurrentTieBrokenByPeer,
            "并发同刻按节点标识字典序确定性裁决".to_string(),
        );
    }
    let remote_wins = incoming.op_id.sequence > existing.op_id.sequence;
    classify_winner(existing, incoming, remote_wins, "按操作序号裁决")
}

fn classify_winner(
    existing: &LwwRegister,
    incoming: &LwwRegister,
    remote_wins: bool,
    reason: &str,
) -> (bool, ConflictResolutionKind, String) {
    if !remote_wins {
        return (
            false,
            ConflictResolutionKind::LocalRetainedRemoteStale,
            format!("保留本地较新状态（{}）", reason),
        );
    }
    if incoming.deleted {
        return (
            true,
            ConflictResolutionKind::TombstoneApplied,
            format!("远端墓碑覆盖本地字段（{}）", reason),
        );
    }
    if existing.deleted {
        return (
            true,
            ConflictResolutionKind::ResurrectedAfterTombstone,
            format!("远端以更新时钟复活已删除字段（{}）", reason),
        );
    }
    (
        true,
        ConflictResolutionKind::RemoteReplacedLocal,
        format!("远端更新值覆盖本地状态（{}）", reason),
    )
}

#[cfg(test)]
mod tests;
