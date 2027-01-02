use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
const DEFAULT_GRACE_PERIOD_MS: u64 = 86_400_000;
const DEFAULT_SCRATCH_GRACE_PERIOD_MS: u64 = 3_600_000;
const DEFAULT_MAX_QUARANTINE_BYTES: u64 = 4_294_967_296;
const DEFAULT_MAX_QUARANTINE_ENTRIES: usize = 2048;
const DEFAULT_MAX_BATCH_DELETE_COUNT: usize = 256;
const DEFAULT_MAX_BATCH_DELETE_BYTES: u64 = 2_147_483_648;
const DEFAULT_MAX_UNDO_DEPTH: u32 = 64;
const MAX_ALLOWED_LOGICAL_NAME_LEN: usize = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MediaAssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RootOwnerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QuarantineBatchId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GcPlanId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RollbackTokenId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaPoolGcError {
    InvalidAssetDescriptor(MediaAssetId, String),
    DuplicateAssetId(MediaAssetId),
    AssetNotFound(MediaAssetId),
    AssetAlreadyPurged(MediaAssetId),
    DuplicateRootOwner(RootOwnerId),
    RootOwnerNotFound(RootOwnerId),
    InvalidRootEntry(RootOwnerId, String),
    SelfDependencyForbidden(MediaAssetId),
    DependencyCycleDetected(MediaAssetId, MediaAssetId),
    InvalidPolicyConfig(String, String),
    ClockRegressionDetected(u64, u64),
    QuarantineEntryNotFound(MediaAssetId),
    PurgeBlockedByActiveSession(String),
    PurgePlanNotFound(GcPlanId),
    PurgePlanStateInvalid(GcPlanId, String, String),
    ToctouRevisionMismatch(GcPlanId, u64, u64),
    AssetResurrectedBeforePurge(GcPlanId, MediaAssetId),
    ChecksumVerificationFailed(MediaAssetId, u64, u64),
    StorageDeletionFailed(MediaAssetId, String),
    RollbackTokenNotFound(RollbackTokenId),
    RollbackSnapshotCorrupted(RollbackTokenId, u64, u64),
    RollbackAlreadyApplied(RollbackTokenId),
}

impl fmt::Display for MediaPoolGcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAssetDescriptor(id, r) => write!(f, "素材 {} 描述信息无效：{}", id.0, r),
            Self::DuplicateAssetId(id) => write!(f, "素材 {} 已存在于媒体池中，禁止重复注册", id.0),
            Self::AssetNotFound(id) => write!(f, "媒体池中未找到素材 {}", id.0),
            Self::AssetAlreadyPurged(id) => write!(f, "素材 {} 已被永久清理，无法继续操作", id.0),
            Self::DuplicateRootOwner(id) => write!(f, "根集合节点 {} 已存在，禁止重复登记", id.0),
            Self::RootOwnerNotFound(id) => write!(f, "未找到根集合节点 {}", id.0),
            Self::InvalidRootEntry(id, r) => write!(f, "根集合节点 {} 参数无效：{}", id.0, r),
            Self::SelfDependencyForbidden(id) => {
                write!(f, "素材 {} 禁止建立指向自身的依赖边", id.0)
            }
            Self::DependencyCycleDetected(a, b) => {
                write!(f, "建立依赖边 {} -> {} 将形成循环引用，已拒绝", a.0, b.0)
            }
            Self::InvalidPolicyConfig(field, r) => {
                write!(f, "垃圾回收策略配置字段 {} 无效：{}", field, r)
            }
            Self::ClockRegressionDetected(last, cur) => {
                write!(
                    f,
                    "检测到单调时钟回拨：上次 {} 毫秒，当前 {} 毫秒",
                    last, cur
                )
            }
            Self::QuarantineEntryNotFound(id) => write!(f, "宽限期隔离区中不存在素材 {}", id.0),
            Self::PurgeBlockedByActiveSession(r) => {
                write!(f, "当前工程会话处于活跃保护期，已阻止清理：{}", r)
            }
            Self::PurgePlanNotFound(id) => write!(f, "未找到安全清理计划 {}", id.0),
            Self::PurgePlanStateInvalid(id, req, act) => {
                write!(f, "清理计划 {} 状态非法：要求 {}，实际 {}", id.0, req, act)
            }
            Self::ToctouRevisionMismatch(id, base, cur) => {
                write!(
                    f,
                    "清理计划 {} 发生并发修订冲突：基准 {}，当前 {}",
                    id.0, base, cur
                )
            }
            Self::AssetResurrectedBeforePurge(pid, aid) => {
                write!(
                    f,
                    "清理计划 {} 执行前素材 {} 已被重新引用复活，已中止删除",
                    pid.0, aid.0
                )
            }
            Self::ChecksumVerificationFailed(id, base, act) => {
                write!(
                    f,
                    "素材 {} 校验和不匹配：基准 {:016x}，实际 {:016x}",
                    id.0, base, act
                )
            }
            Self::StorageDeletionFailed(id, d) => {
                write!(f, "素材 {} 底层存储删除失败：{}", id.0, d)
            }
            Self::RollbackTokenNotFound(id) => write!(f, "未找到回滚快照令牌 {}", id.0),
            Self::RollbackSnapshotCorrupted(id, base, act) => {
                write!(
                    f,
                    "回滚快照 {} 完整性校验失败：基准 {:016x}，实际 {:016x}",
                    id.0, base, act
                )
            }
            Self::RollbackAlreadyApplied(id) => {
                write!(f, "回滚快照 {} 已经执行过恢复，禁止重复回滚", id.0)
            }
        }
    }
}

impl Error for MediaPoolGcError {}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn mix_str(hash: &mut u64, text: &str) {
    mix_u64(hash, text.len() as u64);
    for byte in text.as_bytes() {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MediaAssetKind {
    AudioWave = 1,
    MidiClip = 2,
    PeakCache = 3,
    WaveformOverview = 4,
    FreezeRender = 5,
    TimeStretchBounce = 6,
    SamplerInstrument = 7,
}

impl MediaAssetKind {
    pub fn is_sidecar_cache(self) -> bool {
        matches!(self, Self::PeakCache | Self::WaveformOverview)
    }
}

#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetStorageTier {
    ProjectPool = 1,
    ScratchCache = 2,
    SharedLibraryLink = 3,
}

#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetLifecycleState {
    Active = 1,
    Quarantined = 2,
    PurgePlanned = 3,
    Purged = 4,
    ProtectedOutOfPool = 5,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAssetDescriptor {
    pub asset_id: MediaAssetId,
    pub logical_name: String,
    pub kind: MediaAssetKind,
    pub storage_tier: AssetStorageTier,
    pub byte_size: u64,
    pub content_checksum: u64,
    pub created_at_ms: u64,
    pub is_out_of_pool_link: bool,
    pub is_pinned: bool,
}

impl MediaAssetDescriptor {
    pub fn validate(&self) -> Result<(), MediaPoolGcError> {
        let bad = |msg: &str| MediaPoolGcError::InvalidAssetDescriptor(self.asset_id, msg.into());
        if self.asset_id.0 == 0 {
            return Err(bad("素材编号不能为零"));
        }
        if self.logical_name.trim().is_empty() {
            return Err(bad("素材逻辑名称不能为空"));
        }
        if self.logical_name.len() > MAX_ALLOWED_LOGICAL_NAME_LEN {
            return Err(bad("素材逻辑名称长度超出上限"));
        }
        if self.byte_size == 0 {
            return Err(bad("素材字节大小必须大于零"));
        }
        if self.content_checksum == 0 {
            return Err(bad("素材内容校验和不能为零"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAssetRecord {
    pub asset_id: MediaAssetId,
    pub logical_name: String,
    pub kind: MediaAssetKind,
    pub storage_tier: AssetStorageTier,
    pub byte_size: u64,
    pub content_checksum: u64,
    pub created_at_ms: u64,
    pub last_accessed_at_ms: u64,
    pub is_out_of_pool_link: bool,
    pub is_pinned: bool,
    pub direct_ref_count: u32,
    pub derived_ref_count: u32,
    pub lifecycle: AssetLifecycleState,
}

impl MediaAssetRecord {
    pub fn total_ref_count(&self) -> u32 {
        self.direct_ref_count.saturating_add(self.derived_ref_count)
    }

    pub fn is_purge_protected_by_link(&self) -> bool {
        self.is_out_of_pool_link || self.storage_tier == AssetStorageTier::SharedLibraryLink
    }

    pub fn mix_into_hash(&self, hash: &mut u64) {
        mix_u64(hash, self.asset_id.0);
        mix_str(hash, &self.logical_name);
        mix_u64(hash, self.kind as u64);
        mix_u64(hash, self.storage_tier as u64);
        mix_u64(hash, self.byte_size);
        mix_u64(hash, self.content_checksum);
        mix_u64(hash, self.created_at_ms);
        mix_u64(hash, self.last_accessed_at_ms);
        mix_u64(hash, u64::from(self.is_out_of_pool_link));
        mix_u64(hash, u64::from(self.is_pinned));
        mix_u64(hash, u64::from(self.direct_ref_count));
        mix_u64(hash, u64::from(self.derived_ref_count));
        mix_u64(hash, self.lifecycle as u64);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RootKind {
    ActiveArrangementClip,
    SnapshotArchive,
    UndoStackFrame,
    RedoStackFrame,
    PinnedUserFavorite,
    FrozenTrackRender,
    PendingExportJob,
    ActiveRecordingTake,
}

impl RootKind {
    pub fn is_undo_or_redo(self) -> bool {
        matches!(self, Self::UndoStackFrame | Self::RedoStackFrame)
    }

    pub fn to_reachability_reason(self) -> ReachabilityReason {
        match self {
            Self::ActiveArrangementClip => ReachabilityReason::ActiveArrangement,
            Self::SnapshotArchive => ReachabilityReason::ProjectSnapshot,
            Self::UndoStackFrame | Self::RedoStackFrame => ReachabilityReason::UndoHistoryStack,
            Self::PinnedUserFavorite => ReachabilityReason::PinnedFavorite,
            Self::FrozenTrackRender => ReachabilityReason::FrozenTrack,
            Self::PendingExportJob => ReachabilityReason::PendingExport,
            Self::ActiveRecordingTake => ReachabilityReason::ActiveRecording,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootEntry {
    pub root_id: RootOwnerId,
    pub kind: RootKind,
    pub label: String,
    pub created_at_ms: u64,
    pub undo_depth: Option<u32>,
    pub snapshot_slot: Option<u64>,
    pub is_retained: bool,
    pub referenced_assets: BTreeSet<MediaAssetId>,
}

impl RootEntry {
    pub fn validate(&self) -> Result<(), MediaPoolGcError> {
        let bad = |msg: &str| MediaPoolGcError::InvalidRootEntry(self.root_id, msg.into());
        if self.root_id.0 == 0 {
            return Err(bad("根集合节点编号不能为零"));
        }
        if self.label.trim().is_empty() {
            return Err(bad("根集合节点标签不能为空"));
        }
        if self.kind.is_undo_or_redo() && self.undo_depth.is_none() {
            return Err(bad("撤销或重做栈节点必须提供栈深度信息"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReferenceEdgeKind {
    PeakCacheSidecar,
    WaveformCacheSidecar,
    TimeStretchDerived,
    CompLaneParent,
    AutoSaveCopy,
}

impl ReferenceEdgeKind {
    pub fn is_sidecar(self) -> bool {
        matches!(self, Self::PeakCacheSidecar | Self::WaveformCacheSidecar)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefCountDrift {
    pub asset_id: MediaAssetId,
    pub stored_direct: u32,
    pub actual_direct: u32,
    pub stored_derived: u32,
    pub actual_derived: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRefGraph {
    assets: BTreeMap<MediaAssetId, MediaAssetRecord>,
    roots: BTreeMap<RootOwnerId, RootEntry>,
    outgoing_edges: BTreeMap<MediaAssetId, BTreeMap<MediaAssetId, ReferenceEdgeKind>>,
    revision: u64,
}

impl MediaRefGraph {
    pub fn new() -> Self {
        Self {
            assets: BTreeMap::new(),
            roots: BTreeMap::new(),
            outgoing_edges: BTreeMap::new(),
            revision: 1,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    pub fn asset(&self, asset_id: MediaAssetId) -> Option<&MediaAssetRecord> {
        self.assets.get(&asset_id)
    }

    pub fn assets(&self) -> &BTreeMap<MediaAssetId, MediaAssetRecord> {
        &self.assets
    }

    pub fn roots(&self) -> &BTreeMap<RootOwnerId, RootEntry> {
        &self.roots
    }

    pub fn outgoing_edges_of(
        &self,
        asset_id: MediaAssetId,
    ) -> Option<&BTreeMap<MediaAssetId, ReferenceEdgeKind>> {
        self.outgoing_edges.get(&asset_id)
    }

    pub fn register_asset(&mut self, desc: MediaAssetDescriptor) -> Result<(), MediaPoolGcError> {
        desc.validate()?;
        if self.assets.contains_key(&desc.asset_id) {
            return Err(MediaPoolGcError::DuplicateAssetId(desc.asset_id));
        }
        let lifecycle = if desc.is_out_of_pool_link
            || desc.storage_tier == AssetStorageTier::SharedLibraryLink
        {
            AssetLifecycleState::ProtectedOutOfPool
        } else {
            AssetLifecycleState::Active
        };
        let record = MediaAssetRecord {
            asset_id: desc.asset_id,
            logical_name: desc.logical_name,
            kind: desc.kind,
            storage_tier: desc.storage_tier,
            byte_size: desc.byte_size,
            content_checksum: desc.content_checksum,
            created_at_ms: desc.created_at_ms,
            last_accessed_at_ms: desc.created_at_ms,
            is_out_of_pool_link: desc.is_out_of_pool_link,
            is_pinned: desc.is_pinned,
            direct_ref_count: 0,
            derived_ref_count: 0,
            lifecycle,
        };
        self.assets.insert(desc.asset_id, record);
        self.bump_revision();
        Ok(())
    }

    pub fn register_root(&mut self, entry: RootEntry) -> Result<(), MediaPoolGcError> {
        entry.validate()?;
        if self.roots.contains_key(&entry.root_id) {
            return Err(MediaPoolGcError::DuplicateRootOwner(entry.root_id));
        }
        for &asset_id in &entry.referenced_assets {
            let Some(record) = self.assets.get(&asset_id) else {
                return Err(MediaPoolGcError::AssetNotFound(asset_id));
            };
            if record.lifecycle == AssetLifecycleState::Purged {
                return Err(MediaPoolGcError::AssetAlreadyPurged(asset_id));
            }
        }
        let ts = entry.created_at_ms;
        for &asset_id in &entry.referenced_assets {
            if let Some(record) = self.assets.get_mut(&asset_id) {
                record.direct_ref_count = record.direct_ref_count.saturating_add(1);
                record.last_accessed_at_ms = record.last_accessed_at_ms.max(ts);
            }
        }
        self.roots.insert(entry.root_id, entry);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_root(&mut self, root_id: RootOwnerId) -> Result<RootEntry, MediaPoolGcError> {
        let Some(entry) = self.roots.remove(&root_id) else {
            return Err(MediaPoolGcError::RootOwnerNotFound(root_id));
        };
        for &asset_id in &entry.referenced_assets {
            if let Some(record) = self.assets.get_mut(&asset_id) {
                record.direct_ref_count = record.direct_ref_count.saturating_sub(1);
            }
        }
        self.bump_revision();
        Ok(entry)
    }

    pub fn add_dependency_edge(
        &mut self,
        from: MediaAssetId,
        to: MediaAssetId,
        kind: ReferenceEdgeKind,
    ) -> Result<(), MediaPoolGcError> {
        if from == to {
            return Err(MediaPoolGcError::SelfDependencyForbidden(from));
        }
        for asset_id in [from, to] {
            let Some(record) = self.assets.get(&asset_id) else {
                return Err(MediaPoolGcError::AssetNotFound(asset_id));
            };
            if record.lifecycle == AssetLifecycleState::Purged {
                return Err(MediaPoolGcError::AssetAlreadyPurged(asset_id));
            }
        }
        if self.has_directed_path(to, from) {
            return Err(MediaPoolGcError::DependencyCycleDetected(from, to));
        }
        let existed = self
            .outgoing_edges
            .entry(from)
            .or_default()
            .insert(to, kind)
            .is_some();
        if !existed {
            if let Some(target) = self.assets.get_mut(&to) {
                target.derived_ref_count = target.derived_ref_count.saturating_add(1);
            }
        }
        self.bump_revision();
        Ok(())
    }

    fn has_directed_path(&self, start: MediaAssetId, goal: MediaAssetId) -> bool {
        let mut visited = BTreeSet::new();
        let mut stack = vec![start];
        while let Some(current) = stack.pop() {
            if current == goal {
                return true;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(neighbors) = self.outgoing_edges.get(&current) {
                for &next in neighbors.keys() {
                    if !visited.contains(&next) {
                        stack.push(next);
                    }
                }
            }
        }
        false
    }

    pub fn inject_refcount_drift_for_audit(
        &mut self,
        asset_id: MediaAssetId,
        direct_ref_count: u32,
        derived_ref_count: u32,
    ) -> Result<(), MediaPoolGcError> {
        let Some(record) = self.assets.get_mut(&asset_id) else {
            return Err(MediaPoolGcError::AssetNotFound(asset_id));
        };
        record.direct_ref_count = direct_ref_count;
        record.derived_ref_count = derived_ref_count;
        self.bump_revision();
        Ok(())
    }

    pub fn reconcile_refcounts(&mut self) -> Vec<RefCountDrift> {
        let mut actual_direct: BTreeMap<MediaAssetId, u32> = BTreeMap::new();
        for root in self.roots.values() {
            for &asset_id in &root.referenced_assets {
                let c = actual_direct.entry(asset_id).or_insert(0);
                *c = c.saturating_add(1);
            }
        }
        let mut actual_derived: BTreeMap<MediaAssetId, u32> = BTreeMap::new();
        for targets in self.outgoing_edges.values() {
            for &target_id in targets.keys() {
                let c = actual_derived.entry(target_id).or_insert(0);
                *c = c.saturating_add(1);
            }
        }
        let mut drifts = Vec::new();
        for (&asset_id, record) in &mut self.assets {
            let target_direct = actual_direct.get(&asset_id).copied().map_or(0, |v| v);
            let target_derived = actual_derived.get(&asset_id).copied().map_or(0, |v| v);
            if record.direct_ref_count != target_direct
                || record.derived_ref_count != target_derived
            {
                drifts.push(RefCountDrift {
                    asset_id,
                    stored_direct: record.direct_ref_count,
                    actual_direct: target_direct,
                    stored_derived: record.derived_ref_count,
                    actual_derived: target_derived,
                });
                record.direct_ref_count = target_direct;
                record.derived_ref_count = target_derived;
            }
        }
        if !drifts.is_empty() {
            self.bump_revision();
        }
        drifts
    }

    pub(crate) fn set_lifecycle_internal(
        &mut self,
        asset_id: MediaAssetId,
        lifecycle: AssetLifecycleState,
    ) -> Result<(), MediaPoolGcError> {
        let Some(record) = self.assets.get_mut(&asset_id) else {
            return Err(MediaPoolGcError::AssetNotFound(asset_id));
        };
        record.lifecycle = lifecycle;
        self.bump_revision();
        Ok(())
    }

    pub(crate) fn restore_record_internal(&mut self, record: MediaAssetRecord) {
        self.assets.insert(record.asset_id, record);
        self.bump_revision();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootReachabilityConfig {
    pub max_protected_undo_depth: u32,
    pub protect_redo_stack: bool,
    pub protect_retained_snapshots: bool,
    pub protect_pinned_assets: bool,
    pub treat_out_of_pool_links_as_immutable: bool,
    pub retain_sidecar_caches_of_live_assets: bool,
}

impl Default for RootReachabilityConfig {
    fn default() -> Self {
        Self {
            max_protected_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            protect_redo_stack: true,
            protect_retained_snapshots: true,
            protect_pinned_assets: true,
            treat_out_of_pool_links_as_immutable: true,
            retain_sidecar_caches_of_live_assets: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkColor {
    White,
    Gray,
    Black,
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReachabilityReason {
    ActiveRecording = 1,
    PendingExport = 2,
    ActiveArrangement = 3,
    FrozenTrack = 4,
    ProjectSnapshot = 5,
    UndoHistoryStack = 6,
    PinnedFavorite = 7,
    OutOfPoolImmutableLink = 8,
    TransitiveDependency = 9,
    SidecarOfLiveAsset = 10,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetReachabilityDetail {
    pub asset_id: MediaAssetId,
    pub color: MarkColor,
    pub primary_reason: Option<ReachabilityReason>,
    pub protecting_roots: BTreeSet<RootOwnerId>,
    pub transitive_hops: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkSweepAuditResult {
    pub graph_revision: u64,
    pub audited_at_ms: u64,
    pub active_root_ids: BTreeSet<RootOwnerId>,
    pub ignored_root_ids: BTreeSet<RootOwnerId>,
    pub reachable_assets: BTreeSet<MediaAssetId>,
    pub out_of_pool_protected_assets: BTreeSet<MediaAssetId>,
    pub orphan_candidates: BTreeSet<MediaAssetId>,
    pub purged_assets: BTreeSet<MediaAssetId>,
    pub details: BTreeMap<MediaAssetId, AssetReachabilityDetail>,
    pub total_orphan_bytes: u64,
}

fn root_is_active_for_audit(root: &RootEntry, cfg: &RootReachabilityConfig) -> bool {
    if !root.is_retained {
        return false;
    }
    match root.kind {
        RootKind::ActiveArrangementClip
        | RootKind::FrozenTrackRender
        | RootKind::PendingExportJob
        | RootKind::ActiveRecordingTake
        | RootKind::PinnedUserFavorite => true,
        RootKind::SnapshotArchive => cfg.protect_retained_snapshots,
        RootKind::UndoStackFrame => root
            .undo_depth
            .is_some_and(|d| d <= cfg.max_protected_undo_depth),
        RootKind::RedoStackFrame => {
            cfg.protect_redo_stack
                && root
                    .undo_depth
                    .is_some_and(|d| d <= cfg.max_protected_undo_depth)
        }
    }
}

fn enqueue_mark(
    asset_id: MediaAssetId,
    reason: ReachabilityReason,
    root_id: Option<RootOwnerId>,
    hops: u32,
    details: &mut BTreeMap<MediaAssetId, AssetReachabilityDetail>,
    worklist: &mut VecDeque<MediaAssetId>,
) {
    let Some(detail) = details.get_mut(&asset_id) else {
        return;
    };
    if let Some(rid) = root_id {
        detail.protecting_roots.insert(rid);
    }
    if detail
        .primary_reason
        .is_none_or(|existing| (reason as u8) < (existing as u8))
    {
        detail.primary_reason = Some(reason);
    }
    if detail.color == MarkColor::White {
        detail.color = MarkColor::Gray;
        detail.transitive_hops = hops;
        worklist.push_back(asset_id);
    } else if hops < detail.transitive_hops {
        detail.transitive_hops = hops;
    }
}

pub fn run_root_reachability_audit(
    graph: &MediaRefGraph,
    config: &RootReachabilityConfig,
    audited_at_ms: u64,
) -> MarkSweepAuditResult {
    let mut details: BTreeMap<MediaAssetId, AssetReachabilityDetail> = BTreeMap::new();
    let mut purged_assets = BTreeSet::new();
    let mut out_of_pool_protected_assets = BTreeSet::new();
    let mut worklist = VecDeque::new();

    for (&asset_id, record) in graph.assets() {
        if record.lifecycle == AssetLifecycleState::Purged {
            purged_assets.insert(asset_id);
            continue;
        }
        details.insert(
            asset_id,
            AssetReachabilityDetail {
                asset_id,
                color: MarkColor::White,
                primary_reason: None,
                protecting_roots: BTreeSet::new(),
                transitive_hops: 0,
            },
        );
        if config.protect_pinned_assets && record.is_pinned {
            enqueue_mark(
                asset_id,
                ReachabilityReason::PinnedFavorite,
                None,
                0,
                &mut details,
                &mut worklist,
            );
        }
        if config.treat_out_of_pool_links_as_immutable && record.is_purge_protected_by_link() {
            out_of_pool_protected_assets.insert(asset_id);
            enqueue_mark(
                asset_id,
                ReachabilityReason::OutOfPoolImmutableLink,
                None,
                0,
                &mut details,
                &mut worklist,
            );
        }
    }

    let mut active_root_ids = BTreeSet::new();
    let mut ignored_root_ids = BTreeSet::new();
    for (&root_id, root) in graph.roots() {
        if root_is_active_for_audit(root, config) {
            active_root_ids.insert(root_id);
            let reason = root.kind.to_reachability_reason();
            for &asset_id in &root.referenced_assets {
                enqueue_mark(
                    asset_id,
                    reason,
                    Some(root_id),
                    0,
                    &mut details,
                    &mut worklist,
                );
            }
        } else {
            ignored_root_ids.insert(root_id);
        }
    }

    while let Some(current_id) = worklist.pop_front() {
        let Some(detail) = details.get_mut(&current_id) else {
            continue;
        };
        let next_hops = detail.transitive_hops.saturating_add(1);
        detail.color = MarkColor::Black;
        if let Some(edges) = graph.outgoing_edges_of(current_id) {
            for (&target_id, &edge_kind) in edges {
                if edge_kind.is_sidecar() && !config.retain_sidecar_caches_of_live_assets {
                    continue;
                }
                let reason = if edge_kind.is_sidecar() {
                    ReachabilityReason::SidecarOfLiveAsset
                } else {
                    ReachabilityReason::TransitiveDependency
                };
                enqueue_mark(
                    target_id,
                    reason,
                    None,
                    next_hops,
                    &mut details,
                    &mut worklist,
                );
            }
        }
    }

    let mut reachable_assets = BTreeSet::new();
    let mut orphan_candidates = BTreeSet::new();
    let mut total_orphan_bytes = 0_u64;
    for (&asset_id, detail) in &details {
        if detail.color == MarkColor::Black {
            reachable_assets.insert(asset_id);
        } else {
            orphan_candidates.insert(asset_id);
            if let Some(record) = graph.asset(asset_id) {
                total_orphan_bytes = total_orphan_bytes.saturating_add(record.byte_size);
            }
        }
    }

    MarkSweepAuditResult {
        graph_revision: graph.revision(),
        audited_at_ms,
        active_root_ids,
        ignored_root_ids,
        reachable_assets,
        out_of_pool_protected_assets,
        orphan_candidates,
        purged_assets,
        details,
        total_orphan_bytes,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantinePolicy {
    pub default_grace_period_ms: u64,
    pub scratch_cache_grace_period_ms: u64,
    pub max_quarantine_bytes: u64,
    pub max_quarantine_entries: usize,
    pub allow_pressure_early_eviction: bool,
}

impl Default for QuarantinePolicy {
    fn default() -> Self {
        Self {
            default_grace_period_ms: DEFAULT_GRACE_PERIOD_MS,
            scratch_cache_grace_period_ms: DEFAULT_SCRATCH_GRACE_PERIOD_MS,
            max_quarantine_bytes: DEFAULT_MAX_QUARANTINE_BYTES,
            max_quarantine_entries: DEFAULT_MAX_QUARANTINE_ENTRIES,
            allow_pressure_early_eviction: true,
        }
    }
}

impl QuarantinePolicy {
    pub fn validate(&self) -> Result<(), MediaPoolGcError> {
        for (bad, f, r) in [
            (
                self.default_grace_period_ms == 0,
                "default_grace_period_ms",
                "默认隔离宽限期必须大于零毫秒",
            ),
            (
                self.scratch_cache_grace_period_ms == 0,
                "scratch_cache_grace_period_ms",
                "缓存文件隔离宽限期必须大于零毫秒",
            ),
            (
                self.max_quarantine_bytes == 0,
                "max_quarantine_bytes",
                "隔离区最大容量上限必须大于零字节",
            ),
            (
                self.max_quarantine_entries == 0,
                "max_quarantine_entries",
                "隔离区最大条目数量必须大于零",
            ),
        ] {
            if bad {
                return Err(MediaPoolGcError::InvalidPolicyConfig(f.into(), r.into()));
            }
        }
        Ok(())
    }

    pub fn grace_period_for(&self, record: &MediaAssetRecord) -> u64 {
        if record.storage_tier == AssetStorageTier::ScratchCache || record.kind.is_sidecar_cache() {
            self.scratch_cache_grace_period_ms
        } else {
            self.default_grace_period_ms
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineEntry {
    pub asset_id: MediaAssetId,
    pub batch_id: QuarantineBatchId,
    pub admitted_at_ms: u64,
    pub eligible_for_purge_at_ms: u64,
    pub byte_size: u64,
    pub content_checksum: u64,
    pub is_scratch_cache: bool,
}

impl QuarantineEntry {
    pub fn mix_into_hash(&self, hash: &mut u64) {
        mix_u64(hash, self.asset_id.0);
        mix_u64(hash, self.batch_id.0);
        mix_u64(hash, self.admitted_at_ms);
        mix_u64(hash, self.eligible_for_purge_at_ms);
        mix_u64(hash, self.byte_size);
        mix_u64(hash, self.content_checksum);
        mix_u64(hash, u64::from(self.is_scratch_cache));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineAdmissionReport {
    pub batch_id: QuarantineBatchId,
    pub admitted_assets: BTreeSet<MediaAssetId>,
    pub already_quarantined: BTreeSet<MediaAssetId>,
    pub skipped_protected: BTreeSet<MediaAssetId>,
    pub total_quarantine_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatureCandidateEvaluation {
    pub evaluated_at_ms: u64,
    pub grace_expired_assets: Vec<MediaAssetId>,
    pub pressure_evicted_assets: Vec<MediaAssetId>,
    pub still_in_grace_assets: Vec<MediaAssetId>,
    pub current_quarantine_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuarantineZone {
    policy: QuarantinePolicy,
    entries: BTreeMap<MediaAssetId, QuarantineEntry>,
    next_batch_seq: u64,
}

impl QuarantineZone {
    pub fn new(policy: QuarantinePolicy) -> Result<Self, MediaPoolGcError> {
        policy.validate()?;
        Ok(Self {
            policy,
            entries: BTreeMap::new(),
            next_batch_seq: 1,
        })
    }

    pub fn entries(&self) -> &BTreeMap<MediaAssetId, QuarantineEntry> {
        &self.entries
    }

    pub fn entry(&self, asset_id: MediaAssetId) -> Option<&QuarantineEntry> {
        self.entries.get(&asset_id)
    }

    pub fn total_bytes(&self) -> u64 {
        self.entries
            .values()
            .fold(0_u64, |acc, item| acc.saturating_add(item.byte_size))
    }

    pub fn admit_orphans(
        &mut self,
        graph: &mut MediaRefGraph,
        candidates: &BTreeSet<MediaAssetId>,
        now_ms: u64,
    ) -> Result<QuarantineAdmissionReport, MediaPoolGcError> {
        let batch_id = QuarantineBatchId(self.next_batch_seq);
        self.next_batch_seq = self.next_batch_seq.saturating_add(1);
        let mut admitted_assets = BTreeSet::new();
        let mut already_quarantined = BTreeSet::new();
        let mut skipped_protected = BTreeSet::new();

        for &asset_id in candidates {
            if self.entries.contains_key(&asset_id) {
                already_quarantined.insert(asset_id);
                continue;
            }
            let Some(record) = graph.asset(asset_id).cloned() else {
                return Err(MediaPoolGcError::AssetNotFound(asset_id));
            };
            if record.is_purge_protected_by_link()
                || record.is_pinned
                || record.lifecycle == AssetLifecycleState::Purged
            {
                skipped_protected.insert(asset_id);
                continue;
            }
            let grace = self.policy.grace_period_for(&record);
            let entry = QuarantineEntry {
                asset_id,
                batch_id,
                admitted_at_ms: now_ms,
                eligible_for_purge_at_ms: now_ms.saturating_add(grace),
                byte_size: record.byte_size,
                content_checksum: record.content_checksum,
                is_scratch_cache: record.storage_tier == AssetStorageTier::ScratchCache
                    || record.kind.is_sidecar_cache(),
            };
            graph.set_lifecycle_internal(asset_id, AssetLifecycleState::Quarantined)?;
            self.entries.insert(asset_id, entry);
            admitted_assets.insert(asset_id);
        }

        Ok(QuarantineAdmissionReport {
            batch_id,
            admitted_assets,
            already_quarantined,
            skipped_protected,
            total_quarantine_bytes: self.total_bytes(),
        })
    }

    pub fn resurrect_asset(
        &mut self,
        graph: &mut MediaRefGraph,
        asset_id: MediaAssetId,
    ) -> Result<QuarantineEntry, MediaPoolGcError> {
        let Some(removed) = self.entries.remove(&asset_id) else {
            return Err(MediaPoolGcError::QuarantineEntryNotFound(asset_id));
        };
        graph.set_lifecycle_internal(asset_id, AssetLifecycleState::Active)?;
        Ok(removed)
    }

    pub fn evaluate_mature_candidates(&self, now_ms: u64) -> MatureCandidateEvaluation {
        let mut grace_expired = Vec::new();
        let mut still_in_grace: Vec<&QuarantineEntry> = Vec::new();
        for entry in self.entries.values() {
            if now_ms >= entry.eligible_for_purge_at_ms {
                grace_expired.push(entry.asset_id);
            } else {
                still_in_grace.push(entry);
            }
        }

        let mut remaining_bytes = still_in_grace
            .iter()
            .fold(0_u64, |acc, item| acc.saturating_add(item.byte_size));
        let mut remaining_count = still_in_grace.len();
        let mut pressure_evicted = Vec::new();

        if self.policy.allow_pressure_early_eviction
            && (remaining_bytes > self.policy.max_quarantine_bytes
                || remaining_count > self.policy.max_quarantine_entries)
        {
            still_in_grace.sort_by(|a, b| {
                b.is_scratch_cache
                    .cmp(&a.is_scratch_cache)
                    .then_with(|| a.admitted_at_ms.cmp(&b.admitted_at_ms))
                    .then_with(|| a.asset_id.cmp(&b.asset_id))
            });
            let mut kept = Vec::new();
            for item in still_in_grace {
                if remaining_bytes > self.policy.max_quarantine_bytes
                    || remaining_count > self.policy.max_quarantine_entries
                {
                    pressure_evicted.push(item.asset_id);
                    remaining_bytes = remaining_bytes.saturating_sub(item.byte_size);
                    remaining_count = remaining_count.saturating_sub(1);
                } else {
                    kept.push(item.asset_id);
                }
            }
            return MatureCandidateEvaluation {
                evaluated_at_ms: now_ms,
                grace_expired_assets: grace_expired,
                pressure_evicted_assets: pressure_evicted,
                still_in_grace_assets: kept,
                current_quarantine_bytes: self.total_bytes(),
            };
        }

        MatureCandidateEvaluation {
            evaluated_at_ms: now_ms,
            grace_expired_assets: grace_expired,
            pressure_evicted_assets: pressure_evicted,
            still_in_grace_assets: still_in_grace.into_iter().map(|e| e.asset_id).collect(),
            current_quarantine_bytes: self.total_bytes(),
        }
    }

    pub(crate) fn remove_entry_internal(
        &mut self,
        asset_id: MediaAssetId,
    ) -> Option<QuarantineEntry> {
        self.entries.remove(&asset_id)
    }

    pub(crate) fn restore_entry_internal(&mut self, entry: QuarantineEntry) {
        self.entries.insert(entry.asset_id, entry);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeSafetyConfig {
    pub max_batch_delete_count: usize,
    pub max_batch_delete_bytes: u64,
    pub block_while_recording: bool,
    pub block_while_exporting: bool,
    pub dry_run_only: bool,
    pub require_checksum_match: bool,
}

impl Default for PurgeSafetyConfig {
    fn default() -> Self {
        Self {
            max_batch_delete_count: DEFAULT_MAX_BATCH_DELETE_COUNT,
            max_batch_delete_bytes: DEFAULT_MAX_BATCH_DELETE_BYTES,
            block_while_recording: true,
            block_while_exporting: true,
            dry_run_only: false,
            require_checksum_match: true,
        }
    }
}

impl PurgeSafetyConfig {
    pub fn validate(&self) -> Result<(), MediaPoolGcError> {
        if self.max_batch_delete_count == 0 {
            return Err(MediaPoolGcError::InvalidPolicyConfig(
                "max_batch_delete_count".into(),
                "单批最大清理文件数必须大于零".into(),
            ));
        }
        if self.max_batch_delete_bytes == 0 {
            return Err(MediaPoolGcError::InvalidPolicyConfig(
                "max_batch_delete_bytes".into(),
                "单批最大清理字节数必须大于零".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PurgePlanStatus {
    Planned,
    DryRunCompleted,
    Committed,
    RolledBack,
    Aborted,
}

impl PurgePlanStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Planned => "待执行",
            Self::DryRunCompleted => "演练完成",
            Self::Committed => "已提交清理",
            Self::RolledBack => "已回滚恢复",
            Self::Aborted => "已中止",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeActionItem {
    pub asset_id: MediaAssetId,
    pub logical_name: String,
    pub byte_size: u64,
    pub baseline_checksum: u64,
    pub triggered_by_pressure: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafePurgePlan {
    pub plan_id: GcPlanId,
    pub created_at_ms: u64,
    pub baseline_graph_revision: u64,
    pub dry_run: bool,
    pub status: PurgePlanStatus,
    pub items: Vec<PurgeActionItem>,
    pub deferred_assets: Vec<MediaAssetId>,
    pub total_reclaimable_bytes: u64,
    pub plan_digest: u64,
}

impl SafePurgePlan {
    pub fn compute_digest(
        plan_id: GcPlanId,
        baseline_graph_revision: u64,
        items: &[PurgeActionItem],
    ) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        mix_u64(&mut hash, plan_id.0);
        mix_u64(&mut hash, baseline_graph_revision);
        mix_u64(&mut hash, items.len() as u64);
        for item in items {
            mix_u64(&mut hash, item.asset_id.0);
            mix_str(&mut hash, &item.logical_name);
            mix_u64(&mut hash, item.byte_size);
            mix_u64(&mut hash, item.baseline_checksum);
            mix_u64(&mut hash, u64::from(item.triggered_by_pressure));
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageDeleteDirective {
    ConfirmDeleted { actual_checksum: u64 },
    SimulateIoFailure { detail: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackAssetState {
    pub record: MediaAssetRecord,
    pub quarantine_entry: QuarantineEntry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackSnapshot {
    pub token_id: RollbackTokenId,
    pub plan_id: GcPlanId,
    pub captured_at_ms: u64,
    pub pre_purge_revision: u64,
    pub captured_states: BTreeMap<MediaAssetId, RollbackAssetState>,
    pub integrity_checksum: u64,
    pub applied: bool,
}

impl RollbackSnapshot {
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        mix_u64(&mut hash, self.token_id.0);
        mix_u64(&mut hash, self.plan_id.0);
        mix_u64(&mut hash, self.captured_at_ms);
        mix_u64(&mut hash, self.pre_purge_revision);
        mix_u64(&mut hash, self.captured_states.len() as u64);
        for state in self.captured_states.values() {
            state.record.mix_into_hash(&mut hash);
            state.quarantine_entry.mix_into_hash(&mut hash);
        }
        hash
    }

    pub fn verify_integrity(&self) -> Result<(), MediaPoolGcError> {
        let actual = self.compute_checksum();
        if actual != self.integrity_checksum {
            return Err(MediaPoolGcError::RollbackSnapshotCorrupted(
                self.token_id,
                self.integrity_checksum,
                actual,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurgeExecutionOutcome {
    pub plan_id: GcPlanId,
    pub rollback_token: Option<RollbackTokenId>,
    pub purged_assets: Vec<MediaAssetId>,
    pub reclaimed_bytes: u64,
    pub dry_run: bool,
    pub auto_rolled_back: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPoolHealthSummary {
    pub graph_revision: u64,
    pub total_assets: usize,
    pub active_assets: usize,
    pub quarantined_assets: usize,
    pub purged_assets: usize,
    pub out_of_pool_protected_count: usize,
    pub total_active_bytes: u64,
    pub total_quarantine_bytes: u64,
    pub total_reclaimed_bytes: u64,
    pub active_rollback_snapshots: usize,
}

#[derive(Debug, Clone)]
pub struct MediaPoolGcCoordinator {
    graph: MediaRefGraph,
    reachability_config: RootReachabilityConfig,
    quarantine: QuarantineZone,
    safety_config: PurgeSafetyConfig,
    last_clock_ms: u64,
    recording_active: bool,
    export_active: bool,
    next_plan_seq: u64,
    next_rollback_seq: u64,
    plans: BTreeMap<GcPlanId, SafePurgePlan>,
    rollback_snapshots: BTreeMap<RollbackTokenId, RollbackSnapshot>,
    total_reclaimed_bytes: u64,
}

impl MediaPoolGcCoordinator {
    pub fn new(
        reachability_config: RootReachabilityConfig,
        quarantine_policy: QuarantinePolicy,
        safety_config: PurgeSafetyConfig,
    ) -> Result<Self, MediaPoolGcError> {
        safety_config.validate()?;
        let quarantine = QuarantineZone::new(quarantine_policy)?;
        Ok(Self {
            graph: MediaRefGraph::new(),
            reachability_config,
            quarantine,
            safety_config,
            last_clock_ms: 0,
            recording_active: false,
            export_active: false,
            next_plan_seq: 1,
            next_rollback_seq: 1,
            plans: BTreeMap::new(),
            rollback_snapshots: BTreeMap::new(),
            total_reclaimed_bytes: 0,
        })
    }

    pub fn graph(&self) -> &MediaRefGraph {
        &self.graph
    }

    pub fn quarantine(&self) -> &QuarantineZone {
        &self.quarantine
    }

    pub fn plan(&self, plan_id: GcPlanId) -> Option<&SafePurgePlan> {
        self.plans.get(&plan_id)
    }

    pub fn rollback_snapshot_mut(
        &mut self,
        token_id: RollbackTokenId,
    ) -> Option<&mut RollbackSnapshot> {
        self.rollback_snapshots.get_mut(&token_id)
    }

    pub fn set_session_flags(&mut self, recording: bool, exporting: bool, dry_run: bool) {
        self.recording_active = recording;
        self.export_active = exporting;
        self.safety_config.dry_run_only = dry_run;
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), MediaPoolGcError> {
        if now_ms < self.last_clock_ms {
            return Err(MediaPoolGcError::ClockRegressionDetected(
                self.last_clock_ms,
                now_ms,
            ));
        }
        self.last_clock_ms = now_ms;
        Ok(())
    }

    fn ensure_session_idle(&self, action: &str) -> Result<(), MediaPoolGcError> {
        if self.safety_config.block_while_recording && self.recording_active {
            return Err(MediaPoolGcError::PurgeBlockedByActiveSession(format!(
                "正在进行音频录制，禁止{}",
                action
            )));
        }
        if self.safety_config.block_while_exporting && self.export_active {
            return Err(MediaPoolGcError::PurgeBlockedByActiveSession(format!(
                "正在进行工程导出混音，禁止{}",
                action
            )));
        }
        Ok(())
    }

    pub fn register_asset(&mut self, desc: MediaAssetDescriptor) -> Result<(), MediaPoolGcError> {
        self.graph.register_asset(desc)
    }

    pub fn register_root(&mut self, entry: RootEntry) -> Result<(), MediaPoolGcError> {
        let referenced = entry.referenced_assets.clone();
        self.graph.register_root(entry)?;
        for asset_id in referenced {
            if self.quarantine.entry(asset_id).is_some() {
                self.quarantine.resurrect_asset(&mut self.graph, asset_id)?;
            }
        }
        Ok(())
    }

    pub fn audit_and_quarantine_orphans(
        &mut self,
        now_ms: u64,
    ) -> Result<(MarkSweepAuditResult, QuarantineAdmissionReport), MediaPoolGcError> {
        self.advance_clock(now_ms)?;
        let audit = run_root_reachability_audit(&self.graph, &self.reachability_config, now_ms);
        let resurrect_list: Vec<MediaAssetId> = self
            .quarantine
            .entries()
            .keys()
            .copied()
            .filter(|id| audit.reachable_assets.contains(id))
            .collect();
        for asset_id in resurrect_list {
            self.quarantine.resurrect_asset(&mut self.graph, asset_id)?;
        }
        let admission =
            self.quarantine
                .admit_orphans(&mut self.graph, &audit.orphan_candidates, now_ms)?;
        Ok((audit, admission))
    }

    pub fn build_safe_purge_plan(
        &mut self,
        now_ms: u64,
    ) -> Result<SafePurgePlan, MediaPoolGcError> {
        self.advance_clock(now_ms)?;
        self.ensure_session_idle("生成永久清理计划")?;

        let audit = run_root_reachability_audit(&self.graph, &self.reachability_config, now_ms);
        let mature = self.quarantine.evaluate_mature_candidates(now_ms);
        let mut candidates: Vec<(MediaAssetId, bool)> = mature
            .grace_expired_assets
            .into_iter()
            .map(|id| (id, false))
            .collect();
        candidates.extend(
            mature
                .pressure_evicted_assets
                .into_iter()
                .map(|id| (id, true)),
        );

        let mut items = Vec::new();
        let mut deferred_assets = Vec::new();
        let mut total_bytes = 0_u64;

        for (asset_id, triggered_by_pressure) in candidates {
            if !audit.orphan_candidates.contains(&asset_id) {
                continue;
            }
            let Some(record) = self.graph.asset(asset_id) else {
                continue;
            };
            if record.is_purge_protected_by_link() || record.is_pinned {
                continue;
            }
            let next_bytes = total_bytes.saturating_add(record.byte_size);
            if items.len() >= self.safety_config.max_batch_delete_count
                || (!items.is_empty() && next_bytes > self.safety_config.max_batch_delete_bytes)
            {
                deferred_assets.push(asset_id);
                continue;
            }
            items.push(PurgeActionItem {
                asset_id,
                logical_name: record.logical_name.clone(),
                byte_size: record.byte_size,
                baseline_checksum: record.content_checksum,
                triggered_by_pressure,
            });
            total_bytes = next_bytes;
        }

        for item in &items {
            self.graph
                .set_lifecycle_internal(item.asset_id, AssetLifecycleState::PurgePlanned)?;
        }

        let plan_id = GcPlanId(self.next_plan_seq);
        self.next_plan_seq = self.next_plan_seq.saturating_add(1);
        let baseline_graph_revision = self.graph.revision();
        let plan_digest = SafePurgePlan::compute_digest(plan_id, baseline_graph_revision, &items);

        let plan = SafePurgePlan {
            plan_id,
            created_at_ms: now_ms,
            baseline_graph_revision,
            dry_run: self.safety_config.dry_run_only,
            status: PurgePlanStatus::Planned,
            items,
            deferred_assets,
            total_reclaimable_bytes: total_bytes,
            plan_digest,
        };
        self.plans.insert(plan_id, plan.clone());
        Ok(plan)
    }

    pub fn execute_safe_purge_plan(
        &mut self,
        plan_id: GcPlanId,
        now_ms: u64,
        directives: &BTreeMap<MediaAssetId, StorageDeleteDirective>,
    ) -> Result<PurgeExecutionOutcome, MediaPoolGcError> {
        self.advance_clock(now_ms)?;
        self.ensure_session_idle("执行磁盘删除")?;

        let Some(plan) = self.plans.get(&plan_id).cloned() else {
            return Err(MediaPoolGcError::PurgePlanNotFound(plan_id));
        };
        if plan.status != PurgePlanStatus::Planned {
            return Err(MediaPoolGcError::PurgePlanStateInvalid(
                plan_id,
                PurgePlanStatus::Planned.label_zh().into(),
                plan.status.label_zh().into(),
            ));
        }
        if self.graph.revision() != plan.baseline_graph_revision {
            self.abort_plan(plan_id);
            return Err(MediaPoolGcError::ToctouRevisionMismatch(
                plan_id,
                plan.baseline_graph_revision,
                self.graph.revision(),
            ));
        }

        let fresh_audit =
            run_root_reachability_audit(&self.graph, &self.reachability_config, now_ms);
        for item in &plan.items {
            if !fresh_audit.orphan_candidates.contains(&item.asset_id) {
                self.abort_plan(plan_id);
                return Err(MediaPoolGcError::AssetResurrectedBeforePurge(
                    plan_id,
                    item.asset_id,
                ));
            }
        }

        if plan.dry_run || self.safety_config.dry_run_only {
            for item in &plan.items {
                if self.quarantine.entry(item.asset_id).is_some() {
                    self.graph
                        .set_lifecycle_internal(item.asset_id, AssetLifecycleState::Quarantined)?;
                }
            }
            if let Some(stored) = self.plans.get_mut(&plan_id) {
                stored.status = PurgePlanStatus::DryRunCompleted;
            }
            return Ok(PurgeExecutionOutcome {
                plan_id,
                rollback_token: None,
                purged_assets: Vec::new(),
                reclaimed_bytes: 0,
                dry_run: true,
                auto_rolled_back: false,
            });
        }

        let token_id = self.capture_rollback_snapshot(&plan, now_ms)?;
        let mut purged_assets = Vec::new();
        let mut reclaimed_bytes = 0_u64;

        for item in &plan.items {
            let directive = directives.get(&item.asset_id).cloned().map_or(
                StorageDeleteDirective::ConfirmDeleted {
                    actual_checksum: item.baseline_checksum,
                },
                |d| d,
            );
            let fail_err = match directive {
                StorageDeleteDirective::ConfirmDeleted { actual_checksum } => {
                    if self.safety_config.require_checksum_match
                        && actual_checksum != item.baseline_checksum
                    {
                        Some(MediaPoolGcError::ChecksumVerificationFailed(
                            item.asset_id,
                            item.baseline_checksum,
                            actual_checksum,
                        ))
                    } else {
                        self.quarantine.remove_entry_internal(item.asset_id);
                        self.graph
                            .set_lifecycle_internal(item.asset_id, AssetLifecycleState::Purged)?;
                        purged_assets.push(item.asset_id);
                        reclaimed_bytes = reclaimed_bytes.saturating_add(item.byte_size);
                        None
                    }
                }
                StorageDeleteDirective::SimulateIoFailure { detail } => Some(
                    MediaPoolGcError::StorageDeletionFailed(item.asset_id, detail),
                ),
            };
            if let Some(err) = fail_err {
                self.apply_rollback_internal(token_id)?;
                if let Some(stored) = self.plans.get_mut(&plan_id) {
                    stored.status = PurgePlanStatus::RolledBack;
                }
                return Err(err);
            }
        }

        self.total_reclaimed_bytes = self.total_reclaimed_bytes.saturating_add(reclaimed_bytes);
        if let Some(stored) = self.plans.get_mut(&plan_id) {
            stored.status = PurgePlanStatus::Committed;
        }

        Ok(PurgeExecutionOutcome {
            plan_id,
            rollback_token: Some(token_id),
            purged_assets,
            reclaimed_bytes,
            dry_run: false,
            auto_rolled_back: false,
        })
    }

    fn capture_rollback_snapshot(
        &mut self,
        plan: &SafePurgePlan,
        now_ms: u64,
    ) -> Result<RollbackTokenId, MediaPoolGcError> {
        let token_id = RollbackTokenId(self.next_rollback_seq);
        self.next_rollback_seq = self.next_rollback_seq.saturating_add(1);
        let mut captured_states = BTreeMap::new();
        for item in &plan.items {
            let Some(mut record) = self.graph.asset(item.asset_id).cloned() else {
                return Err(MediaPoolGcError::AssetNotFound(item.asset_id));
            };
            record.lifecycle = AssetLifecycleState::Quarantined;
            let Some(quarantine_entry) = self.quarantine.entry(item.asset_id).cloned() else {
                return Err(MediaPoolGcError::QuarantineEntryNotFound(item.asset_id));
            };
            captured_states.insert(
                item.asset_id,
                RollbackAssetState {
                    record,
                    quarantine_entry,
                },
            );
        }
        let mut snapshot = RollbackSnapshot {
            token_id,
            plan_id: plan.plan_id,
            captured_at_ms: now_ms,
            pre_purge_revision: self.graph.revision(),
            captured_states,
            integrity_checksum: 0,
            applied: false,
        };
        snapshot.integrity_checksum = snapshot.compute_checksum();
        self.rollback_snapshots.insert(token_id, snapshot);
        Ok(token_id)
    }

    pub fn rollback_purge(
        &mut self,
        token_id: RollbackTokenId,
    ) -> Result<Vec<MediaAssetId>, MediaPoolGcError> {
        let restored = self.apply_rollback_internal(token_id)?;
        if let Some(snapshot) = self.rollback_snapshots.get(&token_id) {
            let plan_id = snapshot.plan_id;
            let restored_bytes = snapshot
                .captured_states
                .values()
                .fold(0_u64, |acc, s| acc.saturating_add(s.record.byte_size));
            self.total_reclaimed_bytes = self.total_reclaimed_bytes.saturating_sub(restored_bytes);
            if let Some(plan) = self.plans.get_mut(&plan_id) {
                plan.status = PurgePlanStatus::RolledBack;
            }
        }
        Ok(restored)
    }

    fn apply_rollback_internal(
        &mut self,
        token_id: RollbackTokenId,
    ) -> Result<Vec<MediaAssetId>, MediaPoolGcError> {
        let Some(snapshot) = self.rollback_snapshots.get(&token_id).cloned() else {
            return Err(MediaPoolGcError::RollbackTokenNotFound(token_id));
        };
        if snapshot.applied {
            return Err(MediaPoolGcError::RollbackAlreadyApplied(token_id));
        }
        snapshot.verify_integrity()?;

        let mut restored_ids = Vec::new();
        for (asset_id, state) in snapshot.captured_states {
            self.graph.restore_record_internal(state.record);
            self.quarantine
                .restore_entry_internal(state.quarantine_entry);
            restored_ids.push(asset_id);
        }
        if let Some(stored) = self.rollback_snapshots.get_mut(&token_id) {
            stored.applied = true;
        }
        Ok(restored_ids)
    }

    fn abort_plan(&mut self, plan_id: GcPlanId) {
        if let Some(plan) = self.plans.get(&plan_id).cloned() {
            for item in &plan.items {
                if self.quarantine.entry(item.asset_id).is_some() {
                    let _ = self
                        .graph
                        .set_lifecycle_internal(item.asset_id, AssetLifecycleState::Quarantined);
                }
            }
        }
        if let Some(stored) = self.plans.get_mut(&plan_id) {
            stored.status = PurgePlanStatus::Aborted;
        }
    }

    pub fn health_summary(&self) -> MediaPoolHealthSummary {
        let mut active_assets = 0_usize;
        let mut quarantined_assets = 0_usize;
        let mut purged_assets = 0_usize;
        let mut out_of_pool_protected_count = 0_usize;
        let mut total_active_bytes = 0_u64;

        for record in self.graph.assets().values() {
            match record.lifecycle {
                AssetLifecycleState::Active => {
                    active_assets += 1;
                    total_active_bytes = total_active_bytes.saturating_add(record.byte_size);
                }
                AssetLifecycleState::Quarantined | AssetLifecycleState::PurgePlanned => {
                    quarantined_assets += 1;
                }
                AssetLifecycleState::Purged => purged_assets += 1,
                AssetLifecycleState::ProtectedOutOfPool => {
                    out_of_pool_protected_count += 1;
                    total_active_bytes = total_active_bytes.saturating_add(record.byte_size);
                }
            }
        }

        MediaPoolHealthSummary {
            graph_revision: self.graph.revision(),
            total_assets: self.graph.assets().len(),
            active_assets,
            quarantined_assets,
            purged_assets,
            out_of_pool_protected_count,
            total_active_bytes,
            total_quarantine_bytes: self.quarantine.total_bytes(),
            total_reclaimed_bytes: self.total_reclaimed_bytes,
            active_rollback_snapshots: self
                .rollback_snapshots
                .values()
                .filter(|s| !s.applied)
                .count(),
        }
    }
}

#[cfg(test)]
mod tests;
