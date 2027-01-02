use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MAX_NESTING_DEPTH: usize = 8;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FolderId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CollapseState {
    #[default]
    Expanded,
    Collapsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackMuteState {
    #[default]
    Unmuted,
    Muted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackSoloState {
    #[default]
    Off,
    Soloed,
    SoloSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectiveAudibility {
    Audible,
    MutedExplicit,
    MutedByParent,
    MutedBySolo,
    SoloSafeAudible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderMuteSummary {
    Empty,
    NoneMuted,
    PartiallyMuted,
    AllMuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderSoloSummary {
    Empty,
    NoneSoloed,
    PartiallySoloed,
    AllSoloed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchOperation {
    MuteAll,
    UnmuteAll,
    SoloAll,
    ClearAllSolo,
    ToggleMute,
    ToggleSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FolderBatchScope {
    DirectChildren,
    #[default]
    RecursiveDescendants,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name_zh: String,
    pub parent_folder: Option<FolderId>,
    pub mute: TrackMuteState,
    pub solo: TrackSoloState,
    pub locked: bool,
    pub frozen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderNode {
    pub id: FolderId,
    pub name_zh: String,
    pub parent_folder: Option<FolderId>,
    pub collapse: CollapseState,
    pub own_mute: TrackMuteState,
    pub own_solo: TrackSoloState,
    pub child_tracks: BTreeSet<TrackId>,
    pub child_folders: BTreeSet<FolderId>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollapseSummaryBadge {
    pub folder_id: FolderId,
    pub is_collapsed: bool,
    pub child_track_count: usize,
    pub muted_child_count: usize,
    pub soloed_child_count: usize,
    pub solo_safe_child_count: usize,
    pub effective_audible_count: usize,
    pub has_protected_child: bool,
    pub mute_summary: FolderMuteSummary,
    pub solo_summary: FolderSoloSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackStateSnapshot {
    pub track_id: TrackId,
    pub mute: TrackMuteState,
    pub solo: TrackSoloState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FolderStateSnapshot {
    pub folder_id: FolderId,
    pub collapse: CollapseState,
    pub own_mute: TrackMuteState,
    pub own_solo: TrackSoloState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMutationPreview {
    pub folder_id: FolderId,
    pub scope: FolderBatchScope,
    pub operation: BatchOperation,
    pub affected_tracks: BTreeSet<TrackId>,
    pub affected_folders: BTreeSet<FolderId>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub skipped_locked_folders: BTreeSet<FolderId>,
    pub preserved_solo_safe_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchMutationRecord {
    pub revision_before: u64,
    pub revision_after: u64,
    pub label_zh: String,
    pub folder_id: FolderId,
    pub track_before: BTreeMap<TrackId, TrackStateSnapshot>,
    pub track_after: BTreeMap<TrackId, TrackStateSnapshot>,
    pub folder_before: BTreeMap<FolderId, FolderStateSnapshot>,
    pub folder_after: BTreeMap<FolderId, FolderStateSnapshot>,
    pub skipped_locked_tracks: BTreeSet<TrackId>,
    pub skipped_locked_folders: BTreeSet<FolderId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderCollapseSpecError {
    FolderNotFound(FolderId),
    TrackNotFound(TrackId),
    DuplicateFolder(FolderId),
    DuplicateTrack(TrackId),
    EmptyName,
    SelfParentFolder(FolderId),
    HierarchyCycle(FolderId),
    NestingDepthExceeded {
        max_depth: usize,
        actual_depth: usize,
    },
    FolderProtected(FolderId),
    NothingToUndo,
    NothingToRedo,
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for FolderCollapseSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FolderNotFound(id) => write!(f, "找不到指定的文件夹音轨编号：{}", id.0),
            Self::TrackNotFound(id) => write!(f, "找不到指定的音轨编号：{}", id.0),
            Self::DuplicateFolder(id) => write!(f, "文件夹音轨编号重复：{}", id.0),
            Self::DuplicateTrack(id) => write!(f, "音轨编号重复：{}", id.0),
            Self::EmptyName => write!(f, "音轨或文件夹名称不能为空"),
            Self::SelfParentFolder(id) => write!(f, "文件夹音轨不能将自身设为父级：{}", id.0),
            Self::HierarchyCycle(id) => write!(f, "文件夹音轨层级存在循环引用：{}", id.0),
            Self::NestingDepthExceeded {
                max_depth,
                actual_depth,
            } => write!(
                f,
                "文件夹音轨嵌套深度超出上限（上限 {}，当前 {}）",
                max_depth, actual_depth
            ),
            Self::FolderProtected(id) => write!(f, "文件夹音轨已锁定，无法执行批量操作：{}", id.0),
            Self::NothingToUndo => write!(f, "撤销栈为空，没有可撤销的批量状态变更"),
            Self::NothingToRedo => write!(f, "重做栈为空，没有可重做的批量状态变更"),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "状态修订号冲突，期望 {}，实际 {}", expected, actual)
            }
        }
    }
}

impl Error for FolderCollapseSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderCollapseMuteLedger {
    folders: BTreeMap<FolderId, FolderNode>,
    tracks: BTreeMap<TrackId, TrackNode>,
    revision: u64,
    max_nesting_depth: usize,
    max_undo_depth: usize,
    undo_stack: Vec<BatchMutationRecord>,
    redo_stack: Vec<BatchMutationRecord>,
}

impl Default for FolderCollapseMuteLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl FolderCollapseMuteLedger {
    pub fn new() -> Self {
        Self {
            folders: BTreeMap::new(),
            tracks: BTreeMap::new(),
            revision: 0,
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn with_limits(max_nesting_depth: usize, max_undo_depth: usize) -> Self {
        Self {
            folders: BTreeMap::new(),
            tracks: BTreeMap::new(),
            revision: 0,
            max_nesting_depth: max_nesting_depth.max(1),
            max_undo_depth: max_undo_depth.max(1),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn folder(&self, id: FolderId) -> Option<&FolderNode> {
        self.folders.get(&id)
    }

    pub fn track(&self, id: TrackId) -> Option<&TrackNode> {
        self.tracks.get(&id)
    }

    pub fn register_folder(
        &mut self,
        id: FolderId,
        name_zh: impl Into<String>,
        parent_folder: Option<FolderId>,
    ) -> Result<(), FolderCollapseSpecError> {
        let name = name_zh.into();
        if name.trim().is_empty() {
            return Err(FolderCollapseSpecError::EmptyName);
        }
        if self.folders.contains_key(&id) {
            return Err(FolderCollapseSpecError::DuplicateFolder(id));
        }
        if let Some(parent_id) = parent_folder {
            if parent_id == id {
                return Err(FolderCollapseSpecError::SelfParentFolder(id));
            }
            if !self.folders.contains_key(&parent_id) {
                return Err(FolderCollapseSpecError::FolderNotFound(parent_id));
            }
            let depth = self.folder_depth(parent_id)? + 1;
            if depth > self.max_nesting_depth {
                return Err(FolderCollapseSpecError::NestingDepthExceeded {
                    max_depth: self.max_nesting_depth,
                    actual_depth: depth,
                });
            }
        }
        let node = FolderNode {
            id,
            name_zh: name,
            parent_folder,
            collapse: CollapseState::Expanded,
            own_mute: TrackMuteState::Unmuted,
            own_solo: TrackSoloState::Off,
            child_tracks: BTreeSet::new(),
            child_folders: BTreeSet::new(),
            locked: false,
        };
        self.folders.insert(id, node);
        if let Some(parent_id) = parent_folder
            && let Some(parent) = self.folders.get_mut(&parent_id)
        {
            parent.child_folders.insert(id);
        }
        Ok(())
    }

    pub fn register_track(
        &mut self,
        id: TrackId,
        name_zh: impl Into<String>,
        parent_folder: Option<FolderId>,
    ) -> Result<(), FolderCollapseSpecError> {
        let name = name_zh.into();
        if name.trim().is_empty() {
            return Err(FolderCollapseSpecError::EmptyName);
        }
        if self.tracks.contains_key(&id) {
            return Err(FolderCollapseSpecError::DuplicateTrack(id));
        }
        if let Some(parent_id) = parent_folder
            && !self.folders.contains_key(&parent_id)
        {
            return Err(FolderCollapseSpecError::FolderNotFound(parent_id));
        }
        let node = TrackNode {
            id,
            name_zh: name,
            parent_folder,
            mute: TrackMuteState::Unmuted,
            solo: TrackSoloState::Off,
            locked: false,
            frozen: false,
        };
        self.tracks.insert(id, node);
        if let Some(parent_id) = parent_folder
            && let Some(parent) = self.folders.get_mut(&parent_id)
        {
            parent.child_tracks.insert(id);
        }
        Ok(())
    }

    pub fn set_folder_collapse(
        &mut self,
        folder_id: FolderId,
        collapse: CollapseState,
    ) -> Result<CollapseSummaryBadge, FolderCollapseSpecError> {
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        folder.collapse = collapse;
        self.summarize_folder(folder_id, FolderBatchScope::RecursiveDescendants)
    }

    pub fn set_folder_locked(
        &mut self,
        folder_id: FolderId,
        locked: bool,
    ) -> Result<(), FolderCollapseSpecError> {
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        folder.locked = locked;
        Ok(())
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), FolderCollapseSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderCollapseSpecError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_frozen(
        &mut self,
        track_id: TrackId,
        frozen: bool,
    ) -> Result<(), FolderCollapseSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderCollapseSpecError::TrackNotFound(track_id))?;
        track.frozen = frozen;
        Ok(())
    }

    pub fn set_track_mute(
        &mut self,
        track_id: TrackId,
        mute: TrackMuteState,
    ) -> Result<(), FolderCollapseSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderCollapseSpecError::TrackNotFound(track_id))?;
        track.mute = mute;
        Ok(())
    }

    pub fn set_track_solo(
        &mut self,
        track_id: TrackId,
        solo: TrackSoloState,
    ) -> Result<(), FolderCollapseSpecError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderCollapseSpecError::TrackNotFound(track_id))?;
        track.solo = solo;
        Ok(())
    }

    pub fn set_folder_own_mute(
        &mut self,
        folder_id: FolderId,
        mute: TrackMuteState,
    ) -> Result<(), FolderCollapseSpecError> {
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        folder.own_mute = mute;
        Ok(())
    }

    pub fn set_folder_own_solo(
        &mut self,
        folder_id: FolderId,
        solo: TrackSoloState,
    ) -> Result<(), FolderCollapseSpecError> {
        let folder = self
            .folders
            .get_mut(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        folder.own_solo = solo;
        Ok(())
    }

    pub fn collect_descendants(
        &self,
        folder_id: FolderId,
        scope: FolderBatchScope,
    ) -> Result<(BTreeSet<TrackId>, BTreeSet<FolderId>), FolderCollapseSpecError> {
        let root = self
            .folders
            .get(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        let mut tracks = BTreeSet::new();
        let mut folders = BTreeSet::new();
        for &tid in &root.child_tracks {
            tracks.insert(tid);
        }
        if scope == FolderBatchScope::DirectChildren {
            return Ok((tracks, folders));
        }
        let mut stack: Vec<FolderId> = root.child_folders.iter().copied().collect();
        let mut visited = BTreeSet::new();
        visited.insert(folder_id);
        while let Some(fid) = stack.pop() {
            if !visited.insert(fid) {
                return Err(FolderCollapseSpecError::HierarchyCycle(fid));
            }
            let node = self
                .folders
                .get(&fid)
                .ok_or(FolderCollapseSpecError::FolderNotFound(fid))?;
            folders.insert(fid);
            for &tid in &node.child_tracks {
                tracks.insert(tid);
            }
            for &sub_fid in &node.child_folders {
                stack.push(sub_fid);
            }
        }
        Ok((tracks, folders))
    }

    pub fn any_solo_active(&self) -> bool {
        self.tracks
            .values()
            .any(|t| t.solo == TrackSoloState::Soloed)
            || self
                .folders
                .values()
                .any(|f| f.own_solo == TrackSoloState::Soloed)
    }

    pub fn effective_track_audibility(
        &self,
        track_id: TrackId,
    ) -> Result<EffectiveAudibility, FolderCollapseSpecError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(FolderCollapseSpecError::TrackNotFound(track_id))?;
        if track.mute == TrackMuteState::Muted {
            return Ok(EffectiveAudibility::MutedExplicit);
        }
        if self.has_muted_ancestor(track.parent_folder)? {
            return Ok(EffectiveAudibility::MutedByParent);
        }
        let any_solo = self.any_solo_active();
        if !any_solo {
            return Ok(EffectiveAudibility::Audible);
        }
        if track.solo == TrackSoloState::Soloed {
            return Ok(EffectiveAudibility::Audible);
        }
        if track.solo == TrackSoloState::SoloSafe {
            return Ok(EffectiveAudibility::SoloSafeAudible);
        }
        if self.has_soloed_ancestor(track.parent_folder)? {
            return Ok(EffectiveAudibility::Audible);
        }
        Ok(EffectiveAudibility::MutedBySolo)
    }

    pub fn effective_audibility_map(&self) -> BTreeMap<TrackId, EffectiveAudibility> {
        let mut out = BTreeMap::new();
        for &tid in self.tracks.keys() {
            if let Ok(state) = self.effective_track_audibility(tid) {
                out.insert(tid, state);
            }
        }
        out
    }

    pub fn summarize_folder(
        &self,
        folder_id: FolderId,
        scope: FolderBatchScope,
    ) -> Result<CollapseSummaryBadge, FolderCollapseSpecError> {
        let folder = self
            .folders
            .get(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        let (child_tracks, child_folders) = self.collect_descendants(folder_id, scope)?;
        let total = child_tracks.len();
        let mut muted = 0usize;
        let mut soloed = 0usize;
        let mut solo_safe = 0usize;
        let mut audible = 0usize;
        let mut has_protected = child_folders
            .iter()
            .filter_map(|fid| self.folders.get(fid))
            .any(|f| f.locked);

        for &tid in &child_tracks {
            if let Some(track) = self.tracks.get(&tid) {
                if track.mute == TrackMuteState::Muted {
                    muted += 1;
                }
                match track.solo {
                    TrackSoloState::Soloed => soloed += 1,
                    TrackSoloState::SoloSafe => solo_safe += 1,
                    TrackSoloState::Off => {}
                }
                if track.locked || track.frozen {
                    has_protected = true;
                }
                if let Ok(eff) = self.effective_track_audibility(tid)
                    && matches!(
                        eff,
                        EffectiveAudibility::Audible | EffectiveAudibility::SoloSafeAudible
                    )
                {
                    audible += 1;
                }
            }
        }

        let mute_summary = if total == 0 {
            FolderMuteSummary::Empty
        } else if muted == 0 {
            FolderMuteSummary::NoneMuted
        } else if muted == total {
            FolderMuteSummary::AllMuted
        } else {
            FolderMuteSummary::PartiallyMuted
        };

        let solo_eligible = total.saturating_sub(solo_safe);
        let solo_summary = if total == 0 {
            FolderSoloSummary::Empty
        } else if soloed == 0 {
            FolderSoloSummary::NoneSoloed
        } else if solo_eligible > 0 && soloed == solo_eligible {
            FolderSoloSummary::AllSoloed
        } else {
            FolderSoloSummary::PartiallySoloed
        };

        Ok(CollapseSummaryBadge {
            folder_id,
            is_collapsed: folder.collapse == CollapseState::Collapsed,
            child_track_count: total,
            muted_child_count: muted,
            soloed_child_count: soloed,
            solo_safe_child_count: solo_safe,
            effective_audible_count: audible,
            has_protected_child: has_protected,
            mute_summary,
            solo_summary,
        })
    }

    pub fn preview_batch(
        &self,
        folder_id: FolderId,
        scope: FolderBatchScope,
        operation: BatchOperation,
    ) -> Result<BatchMutationPreview, FolderCollapseSpecError> {
        let root = self
            .folders
            .get(&folder_id)
            .ok_or(FolderCollapseSpecError::FolderNotFound(folder_id))?;
        if root.locked {
            return Err(FolderCollapseSpecError::FolderProtected(folder_id));
        }
        let (tracks, folders) = self.collect_descendants(folder_id, scope)?;
        let is_solo_op = matches!(
            operation,
            BatchOperation::SoloAll | BatchOperation::ClearAllSolo | BatchOperation::ToggleSolo
        );

        let mut affected_tracks = BTreeSet::new();
        let mut skipped_locked_tracks = BTreeSet::new();
        let mut preserved_solo_safe_tracks = BTreeSet::new();
        for &tid in &tracks {
            if let Some(track) = self.tracks.get(&tid) {
                if track.locked || track.frozen {
                    skipped_locked_tracks.insert(tid);
                } else if is_solo_op && track.solo == TrackSoloState::SoloSafe {
                    preserved_solo_safe_tracks.insert(tid);
                } else {
                    affected_tracks.insert(tid);
                }
            }
        }

        let mut affected_folders = BTreeSet::new();
        let mut skipped_locked_folders = BTreeSet::new();
        for &fid in &folders {
            if let Some(folder) = self.folders.get(&fid) {
                if folder.locked {
                    skipped_locked_folders.insert(fid);
                } else {
                    affected_folders.insert(fid);
                }
            }
        }

        Ok(BatchMutationPreview {
            folder_id,
            scope,
            operation,
            affected_tracks,
            affected_folders,
            skipped_locked_tracks,
            skipped_locked_folders,
            preserved_solo_safe_tracks,
        })
    }

    pub fn apply_batch(
        &mut self,
        folder_id: FolderId,
        scope: FolderBatchScope,
        operation: BatchOperation,
        expected_revision: u64,
    ) -> Result<BatchMutationRecord, FolderCollapseSpecError> {
        if self.revision != expected_revision {
            return Err(FolderCollapseSpecError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        let preview = self.preview_batch(folder_id, scope, operation)?;
        let resolved_mute = match operation {
            BatchOperation::MuteAll => Some(TrackMuteState::Muted),
            BatchOperation::UnmuteAll => Some(TrackMuteState::Unmuted),
            BatchOperation::ToggleMute => {
                let all_muted = !preview.affected_tracks.is_empty()
                    && preview
                        .affected_tracks
                        .iter()
                        .filter_map(|id| self.tracks.get(id))
                        .all(|t| t.mute == TrackMuteState::Muted);
                if all_muted {
                    Some(TrackMuteState::Unmuted)
                } else {
                    Some(TrackMuteState::Muted)
                }
            }
            BatchOperation::SoloAll | BatchOperation::ClearAllSolo | BatchOperation::ToggleSolo => {
                None
            }
        };
        let resolved_solo = match operation {
            BatchOperation::SoloAll => Some(TrackSoloState::Soloed),
            BatchOperation::ClearAllSolo => Some(TrackSoloState::Off),
            BatchOperation::ToggleSolo => {
                let any_soloed = preview
                    .affected_tracks
                    .iter()
                    .filter_map(|id| self.tracks.get(id))
                    .any(|t| t.solo == TrackSoloState::Soloed);
                if any_soloed {
                    Some(TrackSoloState::Off)
                } else {
                    Some(TrackSoloState::Soloed)
                }
            }
            BatchOperation::MuteAll | BatchOperation::UnmuteAll | BatchOperation::ToggleMute => {
                None
            }
        };

        let mut track_before = BTreeMap::new();
        let mut track_after = BTreeMap::new();
        for &tid in &preview.affected_tracks {
            if let Some(track) = self.tracks.get_mut(&tid) {
                track_before.insert(
                    tid,
                    TrackStateSnapshot {
                        track_id: tid,
                        mute: track.mute,
                        solo: track.solo,
                    },
                );
                if let Some(next_mute) = resolved_mute {
                    track.mute = next_mute;
                }
                if let Some(next_solo) = resolved_solo {
                    track.solo = next_solo;
                }
                track_after.insert(
                    tid,
                    TrackStateSnapshot {
                        track_id: tid,
                        mute: track.mute,
                        solo: track.solo,
                    },
                );
            }
        }

        let mut folder_before = BTreeMap::new();
        let mut folder_after = BTreeMap::new();
        for &fid in &preview.affected_folders {
            if let Some(folder) = self.folders.get_mut(&fid) {
                folder_before.insert(
                    fid,
                    FolderStateSnapshot {
                        folder_id: fid,
                        collapse: folder.collapse,
                        own_mute: folder.own_mute,
                        own_solo: folder.own_solo,
                    },
                );
                if let Some(next_mute) = resolved_mute {
                    folder.own_mute = next_mute;
                }
                if let Some(next_solo) = resolved_solo {
                    folder.own_solo = next_solo;
                }
                folder_after.insert(
                    fid,
                    FolderStateSnapshot {
                        folder_id: fid,
                        collapse: folder.collapse,
                        own_mute: folder.own_mute,
                        own_solo: folder.own_solo,
                    },
                );
            }
        }

        let revision_before = self.revision;
        let revision_after = revision_before + 1;
        self.revision = revision_after;

        let record = BatchMutationRecord {
            revision_before,
            revision_after,
            label_zh: operation_label_zh(operation).to_string(),
            folder_id,
            track_before,
            track_after,
            folder_before,
            folder_after,
            skipped_locked_tracks: preview.skipped_locked_tracks,
            skipped_locked_folders: preview.skipped_locked_folders,
        };
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo_last(&mut self) -> Result<BatchMutationRecord, FolderCollapseSpecError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(FolderCollapseSpecError::NothingToUndo)?;
        for snap in record.track_before.values() {
            if let Some(track) = self.tracks.get_mut(&snap.track_id) {
                track.mute = snap.mute;
                track.solo = snap.solo;
            }
        }
        for snap in record.folder_before.values() {
            if let Some(folder) = self.folders.get_mut(&snap.folder_id) {
                folder.collapse = snap.collapse;
                folder.own_mute = snap.own_mute;
                folder.own_solo = snap.own_solo;
            }
        }
        self.revision = record.revision_before;
        self.redo_stack.push(record.clone());
        Ok(record)
    }

    pub fn redo_last(&mut self) -> Result<BatchMutationRecord, FolderCollapseSpecError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(FolderCollapseSpecError::NothingToRedo)?;
        for snap in record.track_after.values() {
            if let Some(track) = self.tracks.get_mut(&snap.track_id) {
                track.mute = snap.mute;
                track.solo = snap.solo;
            }
        }
        for snap in record.folder_after.values() {
            if let Some(folder) = self.folders.get_mut(&snap.folder_id) {
                folder.collapse = snap.collapse;
                folder.own_mute = snap.own_mute;
                folder.own_solo = snap.own_solo;
            }
        }
        self.revision = record.revision_after;
        self.undo_stack.push(record.clone());
        Ok(record)
    }

    pub fn visible_tracks(&self) -> Vec<TrackId> {
        let mut out = Vec::new();
        for (&tid, track) in &self.tracks {
            if !self.is_hidden_by_collapse(track.parent_folder) {
                out.push(tid);
            }
        }
        out
    }

    pub fn visible_folders(&self) -> Vec<FolderId> {
        let mut out = Vec::new();
        for (&fid, folder) in &self.folders {
            if !self.is_hidden_by_collapse(folder.parent_folder) {
                out.push(fid);
            }
        }
        out
    }

    pub fn all_summary_badges(
        &self,
        scope: FolderBatchScope,
    ) -> BTreeMap<FolderId, CollapseSummaryBadge> {
        let mut out = BTreeMap::new();
        for &fid in self.folders.keys() {
            if let Ok(badge) = self.summarize_folder(fid, scope) {
                out.insert(fid, badge);
            }
        }
        out
    }

    fn folder_depth(&self, folder_id: FolderId) -> Result<usize, FolderCollapseSpecError> {
        let mut depth = 1usize;
        let mut cursor = Some(folder_id);
        let mut visited = BTreeSet::new();
        while let Some(fid) = cursor {
            if !visited.insert(fid) {
                return Err(FolderCollapseSpecError::HierarchyCycle(fid));
            }
            let node = self
                .folders
                .get(&fid)
                .ok_or(FolderCollapseSpecError::FolderNotFound(fid))?;
            if let Some(parent_id) = node.parent_folder {
                depth += 1;
                cursor = Some(parent_id);
            } else {
                cursor = None;
            }
        }
        Ok(depth)
    }

    fn has_muted_ancestor(
        &self,
        mut parent: Option<FolderId>,
    ) -> Result<bool, FolderCollapseSpecError> {
        let mut visited = BTreeSet::new();
        while let Some(fid) = parent {
            if !visited.insert(fid) {
                return Err(FolderCollapseSpecError::HierarchyCycle(fid));
            }
            let folder = self
                .folders
                .get(&fid)
                .ok_or(FolderCollapseSpecError::FolderNotFound(fid))?;
            if folder.own_mute == TrackMuteState::Muted {
                return Ok(true);
            }
            parent = folder.parent_folder;
        }
        Ok(false)
    }

    fn has_soloed_ancestor(
        &self,
        mut parent: Option<FolderId>,
    ) -> Result<bool, FolderCollapseSpecError> {
        let mut visited = BTreeSet::new();
        while let Some(fid) = parent {
            if !visited.insert(fid) {
                return Err(FolderCollapseSpecError::HierarchyCycle(fid));
            }
            let folder = self
                .folders
                .get(&fid)
                .ok_or(FolderCollapseSpecError::FolderNotFound(fid))?;
            if folder.own_solo == TrackSoloState::Soloed {
                return Ok(true);
            }
            parent = folder.parent_folder;
        }
        Ok(false)
    }

    fn is_hidden_by_collapse(&self, mut parent: Option<FolderId>) -> bool {
        let mut visited = BTreeSet::new();
        while let Some(fid) = parent {
            if !visited.insert(fid) {
                return false;
            }
            if let Some(folder) = self.folders.get(&fid) {
                if folder.collapse == CollapseState::Collapsed {
                    return true;
                }
                parent = folder.parent_folder;
            } else {
                return false;
            }
        }
        false
    }
}

pub fn operation_label_zh(operation: BatchOperation) -> &'static str {
    match operation {
        BatchOperation::MuteAll => "批量静音子轨",
        BatchOperation::UnmuteAll => "批量取消静音子轨",
        BatchOperation::SoloAll => "批量独奏子轨",
        BatchOperation::ClearAllSolo => "批量清除独奏子轨",
        BatchOperation::ToggleMute => "切换子轨静音状态",
        BatchOperation::ToggleSolo => "切换子轨独奏状态",
    }
}

pub fn mute_summary_label_zh(summary: FolderMuteSummary) -> &'static str {
    match summary {
        FolderMuteSummary::Empty => "空文件夹",
        FolderMuteSummary::NoneMuted => "全部未静音",
        FolderMuteSummary::PartiallyMuted => "部分静音",
        FolderMuteSummary::AllMuted => "全部静音",
    }
}

pub fn solo_summary_label_zh(summary: FolderSoloSummary) -> &'static str {
    match summary {
        FolderSoloSummary::Empty => "空文件夹",
        FolderSoloSummary::NoneSoloed => "无独奏",
        FolderSoloSummary::PartiallySoloed => "部分独奏",
        FolderSoloSummary::AllSoloed => "全部独奏",
    }
}

pub fn badge_label_zh(badge: &CollapseSummaryBadge) -> String {
    let state = if badge.is_collapsed {
        "已折叠"
    } else {
        "已展开"
    };
    format!(
        "{}｜子轨 {}｜静音 {}（{}）｜独奏 {}（{}）｜可听 {}",
        state,
        badge.child_track_count,
        badge.muted_child_count,
        mute_summary_label_zh(badge.mute_summary),
        badge.soloed_child_count,
        solo_summary_label_zh(badge.solo_summary),
        badge.effective_audible_count
    )
}

#[cfg(test)]
mod tests;
