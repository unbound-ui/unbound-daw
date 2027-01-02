use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct AssetId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RootId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EpochId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransactionId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetKind {
    AudioRecording,
    ImportedAudio,
    RenderedBounce,
    FreezeAudio,
    SamplerLayer,
    PeakCache,
    ImpulseResponse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetStorageTier {
    ProjectLocal,
    ExternalLinked,
    SharedLibrary,
    ReadOnlyArchive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AssetLifecycleState {
    Active,
    MarkedLive,
    Quarantined,
    Unlinked,
    Purged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GcRootKind {
    TimelineClip,
    TakeLane,
    UndoRedoHistory,
    SamplerInstrument,
    TrackFreezeBackup,
    ProjectSnapshot,
    ActiveRecordingHandle,
    PinnedByUser,
    PluginSidechainAsset,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetRecord {
    pub id: AssetId,
    pub kind: AssetKind,
    pub tier: AssetStorageTier,
    pub lifecycle: AssetLifecycleState,
    pub size_bytes: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub created_at_secs: u64,
    pub last_accessed_at_secs: u64,
    pub quarantined_at_secs: Option<u64>,
    pub content_hash: String,
    pub relative_path: String,
    pub derived_dependencies: BTreeSet<AssetId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcRoot {
    pub id: RootId,
    pub kind: GcRootKind,
    pub label: String,
    pub referenced_assets: BTreeSet<AssetId>,
    pub active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcPolicy {
    pub protect_undo_history: bool,
    pub protect_project_snapshots: bool,
    pub protect_take_lanes: bool,
    pub allow_external_unlink: bool,
    pub allow_immediate_peak_cache_purge: bool,
    pub min_grace_period_secs: u64,
    pub quarantine_retention_secs: u64,
    pub max_sweep_bytes_per_pass: Option<u64>,
    pub max_sweep_items_per_pass: Option<usize>,
    pub dry_run: bool,
}

impl Default for GcPolicy {
    fn default() -> Self {
        Self {
            protect_undo_history: true,
            protect_project_snapshots: true,
            protect_take_lanes: true,
            allow_external_unlink: false,
            allow_immediate_peak_cache_purge: false,
            min_grace_period_secs: 300,
            quarantine_retention_secs: 86_400,
            max_sweep_bytes_per_pass: None,
            max_sweep_items_per_pass: None,
            dry_run: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum OrphanDisposition {
    ProtectedByTier(AssetStorageTier),
    InGracePeriod { remaining_secs: u64 },
    EligibleForQuarantine,
    AlreadyQuarantinedWaiting { remaining_secs: u64 },
    EligibleForPurge,
    EligibleForExternalUnlink,
    AlreadyUnlinked,
    AlreadyPurged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SweepActionKind {
    Quarantine,
    Purge,
    UnlinkExternal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepActionItem {
    pub asset_id: AssetId,
    pub action: SweepActionKind,
    pub size_bytes: u64,
    pub kind: AssetKind,
    pub tier: AssetStorageTier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkReport {
    pub epoch: EpochId,
    pub evaluated_at_secs: u64,
    pub live_assets: BTreeSet<AssetId>,
    pub root_reach_counts: BTreeMap<AssetId, usize>,
    pub reachable_via_dependency: BTreeSet<AssetId>,
    pub orphan_dispositions: BTreeMap<AssetId, OrphanDisposition>,
    pub dangling_references: BTreeMap<RootId, BTreeSet<AssetId>>,
    pub cycle_edges_detected: usize,
    pub total_live_bytes: u64,
    pub total_orphan_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepPlan {
    pub plan_epoch: EpochId,
    pub created_at_secs: u64,
    pub actions: Vec<SweepActionItem>,
    pub deferred_by_budget: BTreeSet<AssetId>,
    pub planned_quarantine_bytes: u64,
    pub planned_purge_bytes: u64,
    pub planned_unlink_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SweepReport {
    pub transaction_id: TransactionId,
    pub epoch_before: EpochId,
    pub epoch_after: EpochId,
    pub executed_at_secs: u64,
    pub dry_run: bool,
    pub quarantined_assets: BTreeSet<AssetId>,
    pub purged_assets: BTreeSet<AssetId>,
    pub unlinked_assets: BTreeSet<AssetId>,
    pub reclaimed_bytes: u64,
    pub quarantined_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GcAuditEntry {
    pub transaction_id: TransactionId,
    pub epoch: EpochId,
    pub executed_at_secs: u64,
    pub dry_run: bool,
    pub quarantined_count: usize,
    pub purged_count: usize,
    pub unlinked_count: usize,
    pub reclaimed_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolStorageSummary {
    pub epoch: EpochId,
    pub total_assets: usize,
    pub active_roots: usize,
    pub total_bytes: u64,
    pub bytes_by_lifecycle: BTreeMap<AssetLifecycleState, u64>,
    pub bytes_by_kind: BTreeMap<AssetKind, u64>,
    pub bytes_by_tier: BTreeMap<AssetStorageTier, u64>,
    pub audit_entries: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GcError {
    InvalidAssetId,
    InvalidRootId,
    EmptyRelativePath(AssetId),
    EmptyContentHash(AssetId),
    InvalidAudioFormat {
        asset_id: AssetId,
        sample_rate_hz: u32,
        channel_count: u16,
    },
    DuplicateAssetId(AssetId),
    AssetNotFound(AssetId),
    DuplicateRootId(RootId),
    RootNotFound(RootId),
    SelfDependencyNotAllowed(AssetId),
    CannotUnregisterLiveAsset(AssetId),
    StaleSweepPlan {
        plan_epoch: EpochId,
        current_epoch: EpochId,
    },
    AssetAlreadyPurged(AssetId),
    AssetNotQuarantined(AssetId),
    InvalidPolicyLimit,
}

impl fmt::Display for GcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAssetId => write!(f, "素材编号无效，不能为零"),
            Self::InvalidRootId => write!(f, "根引用编号无效，不能为零"),
            Self::EmptyRelativePath(id) => {
                write!(f, "素材 {} 缺少有效的相对路径", id.0)
            }
            Self::EmptyContentHash(id) => {
                write!(f, "素材 {} 缺少有效的内容摘要", id.0)
            }
            Self::InvalidAudioFormat {
                asset_id,
                sample_rate_hz,
                channel_count,
            } => write!(
                f,
                "素材 {} 的音频格式无效：采样率 {} 赫兹、声道数 {}",
                asset_id.0, sample_rate_hz, channel_count
            ),
            Self::DuplicateAssetId(id) => {
                write!(f, "素材编号 {} 已存在，无法重复注册", id.0)
            }
            Self::AssetNotFound(id) => {
                write!(f, "未找到编号为 {} 的音频素材", id.0)
            }
            Self::DuplicateRootId(id) => {
                write!(f, "根引用编号 {} 已存在，无法重复注册", id.0)
            }
            Self::RootNotFound(id) => {
                write!(f, "未找到编号为 {} 的根引用记录", id.0)
            }
            Self::SelfDependencyNotAllowed(id) => {
                write!(f, "素材 {} 不能建立指向自身的派生依赖", id.0)
            }
            Self::CannotUnregisterLiveAsset(id) => {
                write!(f, "素材 {} 尚未清除或解绑，禁止从池中注销", id.0)
            }
            Self::StaleSweepPlan {
                plan_epoch,
                current_epoch,
            } => write!(
                f,
                "清除计划已过期：计划纪元为 {}，当前工程纪元为 {}",
                plan_epoch.0, current_epoch.0
            ),
            Self::AssetAlreadyPurged(id) => {
                write!(f, "素材 {} 已永久清除，无法从隔离区恢复", id.0)
            }
            Self::AssetNotQuarantined(id) => {
                write!(f, "素材 {} 当前未处于隔离状态，无需恢复", id.0)
            }
            Self::InvalidPolicyLimit => {
                write!(f, "垃圾回收策略中的单轮数量或字节上限不能为零")
            }
        }
    }
}

impl Error for GcError {}

pub struct OrphanAssetGcEngine {
    policy: GcPolicy,
    epoch: EpochId,
    next_transaction_id: u64,
    assets: BTreeMap<AssetId, AssetRecord>,
    roots: BTreeMap<RootId, GcRoot>,
    audit_log: Vec<GcAuditEntry>,
}

impl OrphanAssetGcEngine {
    pub fn new(policy: GcPolicy) -> Result<Self, GcError> {
        Self::validate_policy(&policy)?;
        Ok(Self {
            policy,
            epoch: EpochId(1),
            next_transaction_id: 1,
            assets: BTreeMap::new(),
            roots: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    fn validate_policy(policy: &GcPolicy) -> Result<(), GcError> {
        if let Some(limit) = policy.max_sweep_bytes_per_pass
            && limit == 0
        {
            return Err(GcError::InvalidPolicyLimit);
        }
        if let Some(limit) = policy.max_sweep_items_per_pass
            && limit == 0
        {
            return Err(GcError::InvalidPolicyLimit);
        }
        Ok(())
    }

    fn bump_epoch(&mut self) {
        self.epoch = EpochId(self.epoch.0.saturating_add(1));
    }

    pub fn policy(&self) -> &GcPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: GcPolicy) -> Result<(), GcError> {
        Self::validate_policy(&policy)?;
        self.policy = policy;
        self.bump_epoch();
        Ok(())
    }

    pub fn current_epoch(&self) -> EpochId {
        self.epoch
    }

    pub fn asset(&self, id: AssetId) -> Option<&AssetRecord> {
        self.assets.get(&id)
    }

    pub fn root(&self, id: RootId) -> Option<&GcRoot> {
        self.roots.get(&id)
    }

    pub fn audit_log(&self) -> &[GcAuditEntry] {
        &self.audit_log
    }

    pub fn register_asset(&mut self, record: AssetRecord) -> Result<(), GcError> {
        if record.id.0 == 0 {
            return Err(GcError::InvalidAssetId);
        }
        if record.relative_path.trim().is_empty() {
            return Err(GcError::EmptyRelativePath(record.id));
        }
        if record.content_hash.trim().is_empty() {
            return Err(GcError::EmptyContentHash(record.id));
        }
        if record.sample_rate_hz == 0 || record.channel_count == 0 {
            return Err(GcError::InvalidAudioFormat {
                asset_id: record.id,
                sample_rate_hz: record.sample_rate_hz,
                channel_count: record.channel_count,
            });
        }
        if self.assets.contains_key(&record.id) {
            return Err(GcError::DuplicateAssetId(record.id));
        }
        if record.derived_dependencies.contains(&record.id) {
            return Err(GcError::SelfDependencyNotAllowed(record.id));
        }
        self.assets.insert(record.id, record);
        self.bump_epoch();
        Ok(())
    }

    pub fn unregister_asset(&mut self, id: AssetId) -> Result<AssetRecord, GcError> {
        let Some(existing) = self.assets.get(&id) else {
            return Err(GcError::AssetNotFound(id));
        };
        match existing.lifecycle {
            AssetLifecycleState::Purged | AssetLifecycleState::Unlinked => {}
            AssetLifecycleState::Active
            | AssetLifecycleState::MarkedLive
            | AssetLifecycleState::Quarantined => {
                return Err(GcError::CannotUnregisterLiveAsset(id));
            }
        }
        let Some(removed) = self.assets.remove(&id) else {
            return Err(GcError::AssetNotFound(id));
        };
        self.bump_epoch();
        Ok(removed)
    }

    pub fn add_dependency(&mut self, from: AssetId, to: AssetId) -> Result<(), GcError> {
        if from == to {
            return Err(GcError::SelfDependencyNotAllowed(from));
        }
        if !self.assets.contains_key(&to) {
            return Err(GcError::AssetNotFound(to));
        }
        let Some(source) = self.assets.get_mut(&from) else {
            return Err(GcError::AssetNotFound(from));
        };
        source.derived_dependencies.insert(to);
        self.bump_epoch();
        Ok(())
    }

    pub fn remove_dependency(&mut self, from: AssetId, to: AssetId) -> Result<bool, GcError> {
        let Some(source) = self.assets.get_mut(&from) else {
            return Err(GcError::AssetNotFound(from));
        };
        let removed = source.derived_dependencies.remove(&to);
        if removed {
            self.bump_epoch();
        }
        Ok(removed)
    }

    pub fn touch_asset(&mut self, id: AssetId, now_secs: u64) -> Result<(), GcError> {
        let Some(asset) = self.assets.get_mut(&id) else {
            return Err(GcError::AssetNotFound(id));
        };
        if now_secs > asset.last_accessed_at_secs {
            asset.last_accessed_at_secs = now_secs;
        }
        self.bump_epoch();
        Ok(())
    }

    pub fn register_root(&mut self, root: GcRoot) -> Result<(), GcError> {
        if root.id.0 == 0 {
            return Err(GcError::InvalidRootId);
        }
        if self.roots.contains_key(&root.id) {
            return Err(GcError::DuplicateRootId(root.id));
        }
        self.roots.insert(root.id, root);
        self.bump_epoch();
        Ok(())
    }

    pub fn update_root_assets(
        &mut self,
        root_id: RootId,
        referenced_assets: BTreeSet<AssetId>,
    ) -> Result<(), GcError> {
        let Some(root) = self.roots.get_mut(&root_id) else {
            return Err(GcError::RootNotFound(root_id));
        };
        root.referenced_assets = referenced_assets;
        self.bump_epoch();
        Ok(())
    }

    pub fn set_root_active(&mut self, root_id: RootId, active: bool) -> Result<(), GcError> {
        let Some(root) = self.roots.get_mut(&root_id) else {
            return Err(GcError::RootNotFound(root_id));
        };
        root.active = active;
        self.bump_epoch();
        Ok(())
    }

    pub fn remove_root(&mut self, root_id: RootId) -> Result<GcRoot, GcError> {
        let Some(removed) = self.roots.remove(&root_id) else {
            return Err(GcError::RootNotFound(root_id));
        };
        self.bump_epoch();
        Ok(removed)
    }

    fn is_root_effective(&self, root: &GcRoot) -> bool {
        if !root.active {
            return false;
        }
        match root.kind {
            GcRootKind::TimelineClip
            | GcRootKind::SamplerInstrument
            | GcRootKind::TrackFreezeBackup
            | GcRootKind::ActiveRecordingHandle
            | GcRootKind::PinnedByUser
            | GcRootKind::PluginSidechainAsset => true,
            GcRootKind::UndoRedoHistory => self.policy.protect_undo_history,
            GcRootKind::ProjectSnapshot => self.policy.protect_project_snapshots,
            GcRootKind::TakeLane => self.policy.protect_take_lanes,
        }
    }

    fn classify_orphan(&self, asset: &AssetRecord, now_secs: u64) -> OrphanDisposition {
        match asset.lifecycle {
            AssetLifecycleState::Purged => return OrphanDisposition::AlreadyPurged,
            AssetLifecycleState::Unlinked => return OrphanDisposition::AlreadyUnlinked,
            AssetLifecycleState::Quarantined => {
                let quarantined_at = match asset.quarantined_at_secs {
                    Some(ts) => ts,
                    None => asset.last_accessed_at_secs,
                };
                let elapsed = now_secs.saturating_sub(quarantined_at);
                if elapsed >= self.policy.quarantine_retention_secs {
                    return OrphanDisposition::EligibleForPurge;
                }
                return OrphanDisposition::AlreadyQuarantinedWaiting {
                    remaining_secs: self
                        .policy
                        .quarantine_retention_secs
                        .saturating_sub(elapsed),
                };
            }
            AssetLifecycleState::Active | AssetLifecycleState::MarkedLive => {}
        }

        match asset.tier {
            AssetStorageTier::SharedLibrary | AssetStorageTier::ReadOnlyArchive => {
                return OrphanDisposition::ProtectedByTier(asset.tier);
            }
            AssetStorageTier::ExternalLinked => {
                if self.policy.allow_external_unlink {
                    return OrphanDisposition::EligibleForExternalUnlink;
                }
                return OrphanDisposition::ProtectedByTier(asset.tier);
            }
            AssetStorageTier::ProjectLocal => {}
        }

        let reference_time = if asset.last_accessed_at_secs > asset.created_at_secs {
            asset.last_accessed_at_secs
        } else {
            asset.created_at_secs
        };
        let elapsed = now_secs.saturating_sub(reference_time);
        if elapsed < self.policy.min_grace_period_secs {
            return OrphanDisposition::InGracePeriod {
                remaining_secs: self.policy.min_grace_period_secs.saturating_sub(elapsed),
            };
        }

        if asset.kind == AssetKind::PeakCache && self.policy.allow_immediate_peak_cache_purge {
            OrphanDisposition::EligibleForPurge
        } else {
            OrphanDisposition::EligibleForQuarantine
        }
    }

    pub fn mark(&mut self, now_secs: u64) -> MarkReport {
        let mut live_assets = BTreeSet::new();
        let mut root_reach_counts: BTreeMap<AssetId, usize> = BTreeMap::new();
        let mut reachable_via_dependency = BTreeSet::new();
        let mut dangling_references: BTreeMap<RootId, BTreeSet<AssetId>> = BTreeMap::new();
        let mut queue = VecDeque::new();
        let mut cycle_edges_detected = 0usize;

        for (root_id, root) in &self.roots {
            if !self.is_root_effective(root) {
                continue;
            }
            for &asset_id in &root.referenced_assets {
                match self.assets.get(&asset_id) {
                    Some(record)
                        if record.lifecycle != AssetLifecycleState::Purged
                            && record.lifecycle != AssetLifecycleState::Unlinked =>
                    {
                        let entry = root_reach_counts.entry(asset_id).or_insert(0usize);
                        *entry = (*entry).saturating_add(1);
                        if live_assets.insert(asset_id) {
                            queue.push_back(asset_id);
                        }
                    }
                    _ => {
                        dangling_references
                            .entry(*root_id)
                            .or_default()
                            .insert(asset_id);
                    }
                }
            }
        }

        let mut direct_roots = BTreeSet::new();
        for &id in root_reach_counts.keys() {
            direct_roots.insert(id);
        }

        while let Some(current_id) = queue.pop_front() {
            let deps = match self.assets.get(&current_id) {
                Some(rec) => rec.derived_dependencies.clone(),
                None => BTreeSet::new(),
            };
            for dep_id in deps {
                match self.assets.get(&dep_id) {
                    Some(dep_rec)
                        if dep_rec.lifecycle != AssetLifecycleState::Purged
                            && dep_rec.lifecycle != AssetLifecycleState::Unlinked =>
                    {
                        if live_assets.contains(&dep_id) {
                            cycle_edges_detected = cycle_edges_detected.saturating_add(1);
                        } else {
                            live_assets.insert(dep_id);
                            if !direct_roots.contains(&dep_id) {
                                reachable_via_dependency.insert(dep_id);
                            }
                            queue.push_back(dep_id);
                        }
                    }
                    _ => {}
                }
            }
        }

        for (&asset_id, record) in &mut self.assets {
            if live_assets.contains(&asset_id) {
                if record.lifecycle == AssetLifecycleState::Active {
                    record.lifecycle = AssetLifecycleState::MarkedLive;
                }
            } else if record.lifecycle == AssetLifecycleState::MarkedLive {
                record.lifecycle = AssetLifecycleState::Active;
            }
        }

        let mut orphan_dispositions = BTreeMap::new();
        let mut total_live_bytes = 0u64;
        let mut total_orphan_bytes = 0u64;

        for (&asset_id, record) in &self.assets {
            if live_assets.contains(&asset_id) {
                total_live_bytes = total_live_bytes.saturating_add(record.size_bytes);
            } else {
                let disposition = self.classify_orphan(record, now_secs);
                if record.lifecycle != AssetLifecycleState::Purged
                    && record.lifecycle != AssetLifecycleState::Unlinked
                {
                    total_orphan_bytes = total_orphan_bytes.saturating_add(record.size_bytes);
                }
                orphan_dispositions.insert(asset_id, disposition);
            }
        }

        MarkReport {
            epoch: self.epoch,
            evaluated_at_secs: now_secs,
            live_assets,
            root_reach_counts,
            reachable_via_dependency,
            orphan_dispositions,
            dangling_references,
            cycle_edges_detected,
            total_live_bytes,
            total_orphan_bytes,
        }
    }

    pub fn build_sweep_plan(&self, mark_report: &MarkReport) -> Result<SweepPlan, GcError> {
        if mark_report.epoch != self.epoch {
            return Err(GcError::StaleSweepPlan {
                plan_epoch: mark_report.epoch,
                current_epoch: self.epoch,
            });
        }

        let mut actions = Vec::new();
        let mut deferred_by_budget = BTreeSet::new();
        let mut planned_quarantine_bytes = 0u64;
        let mut planned_purge_bytes = 0u64;
        let mut planned_unlink_count = 0usize;
        let mut accumulated_bytes = 0u64;

        for (&asset_id, &disposition) in &mark_report.orphan_dispositions {
            let action = match disposition {
                OrphanDisposition::EligibleForQuarantine => SweepActionKind::Quarantine,
                OrphanDisposition::EligibleForPurge => SweepActionKind::Purge,
                OrphanDisposition::EligibleForExternalUnlink => SweepActionKind::UnlinkExternal,
                OrphanDisposition::ProtectedByTier(_)
                | OrphanDisposition::InGracePeriod { .. }
                | OrphanDisposition::AlreadyQuarantinedWaiting { .. }
                | OrphanDisposition::AlreadyUnlinked
                | OrphanDisposition::AlreadyPurged => continue,
            };

            let Some(record) = self.assets.get(&asset_id) else {
                continue;
            };

            let item_cap_exceeded = match self.policy.max_sweep_items_per_pass {
                Some(max_items) => actions.len() >= max_items,
                None => false,
            };
            let byte_cap_exceeded = match self.policy.max_sweep_bytes_per_pass {
                Some(max_bytes) => {
                    !actions.is_empty()
                        && accumulated_bytes.saturating_add(record.size_bytes) > max_bytes
                }
                None => false,
            };

            if item_cap_exceeded || byte_cap_exceeded {
                deferred_by_budget.insert(asset_id);
                continue;
            }

            accumulated_bytes = accumulated_bytes.saturating_add(record.size_bytes);
            match action {
                SweepActionKind::Quarantine => {
                    planned_quarantine_bytes =
                        planned_quarantine_bytes.saturating_add(record.size_bytes);
                }
                SweepActionKind::Purge => {
                    planned_purge_bytes = planned_purge_bytes.saturating_add(record.size_bytes);
                }
                SweepActionKind::UnlinkExternal => {
                    planned_unlink_count = planned_unlink_count.saturating_add(1);
                }
            }

            actions.push(SweepActionItem {
                asset_id,
                action,
                size_bytes: record.size_bytes,
                kind: record.kind,
                tier: record.tier,
            });
        }

        Ok(SweepPlan {
            plan_epoch: mark_report.epoch,
            created_at_secs: mark_report.evaluated_at_secs,
            actions,
            deferred_by_budget,
            planned_quarantine_bytes,
            planned_purge_bytes,
            planned_unlink_count,
        })
    }

    pub fn execute_sweep(
        &mut self,
        plan: &SweepPlan,
        now_secs: u64,
    ) -> Result<SweepReport, GcError> {
        if plan.plan_epoch != self.epoch {
            return Err(GcError::StaleSweepPlan {
                plan_epoch: plan.plan_epoch,
                current_epoch: self.epoch,
            });
        }

        let epoch_before = self.epoch;
        let transaction_id = TransactionId(self.next_transaction_id);
        self.next_transaction_id = self.next_transaction_id.saturating_add(1);

        let mut quarantined_assets = BTreeSet::new();
        let mut purged_assets = BTreeSet::new();
        let mut unlinked_assets = BTreeSet::new();
        let mut reclaimed_bytes = 0u64;
        let mut quarantined_bytes = 0u64;

        for item in &plan.actions {
            let Some(record) = self.assets.get_mut(&item.asset_id) else {
                continue;
            };
            match item.action {
                SweepActionKind::Quarantine => {
                    if !self.policy.dry_run {
                        record.lifecycle = AssetLifecycleState::Quarantined;
                        record.quarantined_at_secs = Some(now_secs);
                    }
                    quarantined_assets.insert(item.asset_id);
                    quarantined_bytes = quarantined_bytes.saturating_add(record.size_bytes);
                }
                SweepActionKind::Purge => {
                    if !self.policy.dry_run {
                        record.lifecycle = AssetLifecycleState::Purged;
                    }
                    purged_assets.insert(item.asset_id);
                    reclaimed_bytes = reclaimed_bytes.saturating_add(record.size_bytes);
                }
                SweepActionKind::UnlinkExternal => {
                    if !self.policy.dry_run {
                        record.lifecycle = AssetLifecycleState::Unlinked;
                    }
                    unlinked_assets.insert(item.asset_id);
                }
            }
        }

        if !self.policy.dry_run && !plan.actions.is_empty() {
            self.bump_epoch();
        }

        let epoch_after = self.epoch;
        self.audit_log.push(GcAuditEntry {
            transaction_id,
            epoch: epoch_after,
            executed_at_secs: now_secs,
            dry_run: self.policy.dry_run,
            quarantined_count: quarantined_assets.len(),
            purged_count: purged_assets.len(),
            unlinked_count: unlinked_assets.len(),
            reclaimed_bytes,
        });

        Ok(SweepReport {
            transaction_id,
            epoch_before,
            epoch_after,
            executed_at_secs: now_secs,
            dry_run: self.policy.dry_run,
            quarantined_assets,
            purged_assets,
            unlinked_assets,
            reclaimed_bytes,
            quarantined_bytes,
        })
    }

    pub fn restore_from_quarantine(
        &mut self,
        asset_id: AssetId,
        now_secs: u64,
    ) -> Result<(), GcError> {
        let Some(record) = self.assets.get_mut(&asset_id) else {
            return Err(GcError::AssetNotFound(asset_id));
        };
        match record.lifecycle {
            AssetLifecycleState::Purged => return Err(GcError::AssetAlreadyPurged(asset_id)),
            AssetLifecycleState::Quarantined => {
                record.lifecycle = AssetLifecycleState::Active;
                record.quarantined_at_secs = None;
                if now_secs > record.last_accessed_at_secs {
                    record.last_accessed_at_secs = now_secs;
                }
            }
            AssetLifecycleState::Active
            | AssetLifecycleState::MarkedLive
            | AssetLifecycleState::Unlinked => {
                return Err(GcError::AssetNotQuarantined(asset_id));
            }
        }
        self.bump_epoch();
        Ok(())
    }

    pub fn summarize_pool(&self) -> PoolStorageSummary {
        let mut bytes_by_lifecycle: BTreeMap<AssetLifecycleState, u64> = BTreeMap::new();
        let mut bytes_by_kind: BTreeMap<AssetKind, u64> = BTreeMap::new();
        let mut bytes_by_tier: BTreeMap<AssetStorageTier, u64> = BTreeMap::new();
        let mut total_bytes = 0u64;

        for record in self.assets.values() {
            total_bytes = total_bytes.saturating_add(record.size_bytes);
            let lc_entry = bytes_by_lifecycle.entry(record.lifecycle).or_insert(0u64);
            *lc_entry = (*lc_entry).saturating_add(record.size_bytes);

            let kind_entry = bytes_by_kind.entry(record.kind).or_insert(0u64);
            *kind_entry = (*kind_entry).saturating_add(record.size_bytes);

            let tier_entry = bytes_by_tier.entry(record.tier).or_insert(0u64);
            *tier_entry = (*tier_entry).saturating_add(record.size_bytes);
        }

        let active_roots = self.roots.values().filter(|r| r.active).count();

        PoolStorageSummary {
            epoch: self.epoch,
            total_assets: self.assets.len(),
            active_roots,
            total_bytes,
            bytes_by_lifecycle,
            bytes_by_kind,
            bytes_by_tier,
            audit_entries: self.audit_log.len(),
        }
    }
}

#[cfg(test)]
mod tests;
