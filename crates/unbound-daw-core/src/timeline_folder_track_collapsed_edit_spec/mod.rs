use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FolderTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChildTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TickRange {
    pub start: u64,
    pub end: u64,
}

impl TickRange {
    pub fn new(start: u64, end: u64) -> Option<Self> {
        if start < end {
            Some(Self { start, end })
        } else {
            None
        }
    }

    pub fn is_valid(self) -> bool {
        self.start < self.end
    }

    pub fn len(self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn is_empty(self) -> bool {
        self.start >= self.end
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn contains_point(self, tick: u64) -> bool {
        self.start < tick && tick < self.end
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let start = self.start.max(other.start);
        let end = self.end.min(other.end);
        Self::new(start, end)
    }

    pub fn shifted_to(self, target_start: u64) -> Option<Self> {
        if !self.is_valid() {
            return None;
        }
        let target_end = target_start.checked_add(self.len())?;
        Self::new(target_start, target_end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderEditOp {
    Cut,
    Copy,
    Move,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FolderTrackState {
    #[default]
    Collapsed,
    Expanded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackProtection {
    #[default]
    None,
    Locked,
    Frozen,
    ReadOnly,
}

impl TrackProtection {
    pub fn is_protected(self) -> bool {
        self != Self::None
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "可编辑",
            Self::Locked => "已锁定",
            Self::Frozen => "已冻结",
            Self::ReadOnly => "只读",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PropagationScope {
    #[default]
    AllDirectChildren,
    RecursiveSubtree,
    ActiveUnlockedOnly,
    SelectedChildrenOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OverlapResolution {
    #[default]
    RejectOverlap,
    AutoCrossfade,
    TrimExisting,
    OverwriteRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeConstraint {
    pub min_ticks: u64,
    pub max_ticks: u64,
    pub max_ratio_percent: u8,
}

impl Default for CrossfadeConstraint {
    fn default() -> Self {
        Self {
            min_ticks: 16,
            max_ticks: 960,
            max_ratio_percent: 50,
        }
    }
}

impl CrossfadeConstraint {
    pub fn is_valid(self) -> bool {
        self.min_ticks > 0
            && self.min_ticks <= self.max_ticks
            && self.max_ratio_percent > 0
            && self.max_ratio_percent <= 50
    }

    pub fn clamped_duration(self, overlap_len: u64, clip_len: u64) -> u64 {
        let ratio_cap = clip_len.saturating_mul(u64::from(self.max_ratio_percent)) / 100;
        let hard_cap = self.max_ticks.min(ratio_cap);
        if hard_cap < self.min_ticks {
            hard_cap
        } else {
            overlap_len.clamp(self.min_ticks, hard_cap)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildClipRecord {
    pub clip_id: ClipId,
    pub track_id: ChildTrackId,
    pub range: TickRange,
    pub source_offset_ticks: u64,
    pub is_pinned: bool,
    pub is_muted: bool,
    pub edit_group: Option<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildTrackRecord {
    pub track_id: ChildTrackId,
    pub parent_folder_id: FolderTrackId,
    pub depth: u8,
    pub protection: TrackProtection,
    pub clips: BTreeMap<ClipId, ChildClipRecord>,
    pub automation_points: BTreeSet<u64>,
    pub selected_for_edit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderTrackNode {
    pub folder_id: FolderTrackId,
    pub parent_folder_id: Option<FolderTrackId>,
    pub state: FolderTrackState,
    pub protection: TrackProtection,
    pub direct_children: BTreeSet<ChildTrackId>,
    pub child_folders: BTreeSet<FolderTrackId>,
    pub max_nesting_depth: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEditSnapshot {
    pub folders: BTreeMap<FolderTrackId, FolderTrackNode>,
    pub tracks: BTreeMap<ChildTrackId, ChildTrackRecord>,
    pub revision: u64,
}

impl FolderEditSnapshot {
    pub fn new(revision: u64) -> Self {
        Self {
            folders: BTreeMap::new(),
            tracks: BTreeMap::new(),
            revision,
        }
    }

    pub fn insert_folder(&mut self, folder: FolderTrackNode) {
        self.folders.insert(folder.folder_id, folder);
    }

    pub fn insert_track(&mut self, track: ChildTrackRecord) {
        self.tracks.insert(track.track_id, track);
    }

    pub fn next_clip_id(&self) -> ClipId {
        let mut max_id = 0u64;
        for track in self.tracks.values() {
            if let Some(last_key) = track.clips.keys().next_back() {
                if last_key.0 > max_id {
                    max_id = last_key.0;
                }
            }
        }
        ClipId(max_id.saturating_add(1))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEditRequest {
    pub request_id: u64,
    pub folder_id: FolderTrackId,
    pub op: FolderEditOp,
    pub source_range: TickRange,
    pub target_start_tick: Option<u64>,
    pub scope: PropagationScope,
    pub overlap_resolution: OverlapResolution,
    pub allow_partial_locked_skip: bool,
    pub propagate_automation: bool,
    pub crossfade: CrossfadeConstraint,
    pub max_affected_tracks: usize,
    pub max_affected_clips: usize,
    pub base_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildTrackEditPlan {
    pub track_id: ChildTrackId,
    pub op: FolderEditOp,
    pub affected_clips: BTreeSet<ClipId>,
    pub split_points: BTreeSet<u64>,
    pub overlap_clip_ids: BTreeSet<ClipId>,
    pub crossfade_windows: BTreeMap<ClipId, u64>,
    pub automation_points_in_range: usize,
    pub copied_clip_count: usize,
    pub cut_clip_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderEditValidationPlan {
    pub request_id: u64,
    pub folder_id: FolderTrackId,
    pub op: FolderEditOp,
    pub source_range: TickRange,
    pub target_range: Option<TickRange>,
    pub visited_folders: BTreeSet<FolderTrackId>,
    pub child_plans: BTreeMap<ChildTrackId, ChildTrackEditPlan>,
    pub skipped_tracks: BTreeMap<ChildTrackId, FolderEditError>,
    pub overlap_resolution: OverlapResolution,
    pub propagate_automation: bool,
    pub total_affected_clips: usize,
    pub total_split_points: usize,
    pub total_crossfade_windows: usize,
    pub total_automation_points: usize,
    pub is_partial_skip: bool,
    pub resulting_revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderEditError {
    FolderNotFound(FolderTrackId),
    FolderNotCollapsed(FolderTrackId),
    FolderProtected {
        folder_id: FolderTrackId,
        protection: TrackProtection,
    },
    CycleDetected(FolderTrackId),
    NestingDepthExceeded {
        folder_id: FolderTrackId,
        depth: u8,
        limit: u8,
    },
    InvalidSourceRange {
        start: u64,
        end: u64,
    },
    MissingTargetStart,
    TargetTickOverflow,
    NoOpSameRange,
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    ChildTrackNotFound(ChildTrackId),
    ChildTrackProtected {
        track_id: ChildTrackId,
        protection: TrackProtection,
    },
    PinnedClipBlocked {
        track_id: ChildTrackId,
        clip_id: ClipId,
    },
    OverlapRejected {
        track_id: ChildTrackId,
        clip_id: ClipId,
    },
    CrossfadeConstraintInvalid,
    NoEligibleChildren(FolderTrackId),
    AffectedTrackLimitExceeded {
        count: usize,
        limit: usize,
    },
    AffectedClipLimitExceeded {
        count: usize,
        limit: usize,
    },
    DuplicateChildOwnership {
        track_id: ChildTrackId,
        existing_folder: FolderTrackId,
        duplicate_folder: FolderTrackId,
    },
    InvalidClipRange {
        track_id: ChildTrackId,
        clip_id: ClipId,
    },
}

impl fmt::Display for FolderEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FolderNotFound(id) => {
                write!(f, "未找到指定的文件夹轨（编号：{}）", id.0)
            }
            Self::FolderNotCollapsed(id) => {
                write!(
                    f,
                    "文件夹轨未处于折叠状态，禁止顶层块级传播（编号：{}）",
                    id.0
                )
            }
            Self::FolderProtected {
                folder_id,
                protection,
            } => {
                write!(
                    f,
                    "文件夹轨{}，无法执行块级编辑（编号：{}）",
                    protection.label_zh(),
                    folder_id.0
                )
            }
            Self::CycleDetected(id) => {
                write!(f, "检测到文件夹轨层级循环引用（编号：{}）", id.0)
            }
            Self::NestingDepthExceeded {
                folder_id,
                depth,
                limit,
            } => {
                write!(
                    f,
                    "文件夹轨嵌套深度 {} 超出上限 {}（编号：{}）",
                    depth, limit, folder_id.0
                )
            }
            Self::InvalidSourceRange { start, end } => {
                write!(f, "源时间区间无效：起始 {} 必须小于结束 {}", start, end)
            }
            Self::MissingTargetStart => {
                write!(f, "复制或移动操作必须指定目标起始时刻")
            }
            Self::TargetTickOverflow => {
                write!(f, "目标时间区间发生正向溢出")
            }
            Self::NoOpSameRange => {
                write!(f, "移动操作的源区间与目标区间完全相同，无需执行")
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突：期望 {}，当前实际为 {}", expected, actual)
            }
            Self::ChildTrackNotFound(id) => {
                write!(f, "未找到子轨记录（编号：{}）", id.0)
            }
            Self::ChildTrackProtected {
                track_id,
                protection,
            } => {
                write!(
                    f,
                    "子轨{}，无法接收传播编辑（编号：{}）",
                    protection.label_zh(),
                    track_id.0
                )
            }
            Self::PinnedClipBlocked { track_id, clip_id } => {
                write!(
                    f,
                    "子轨 {} 中的片段 {} 已固定，禁止剪切或移动覆盖",
                    track_id.0, clip_id.0
                )
            }
            Self::OverlapRejected { track_id, clip_id } => {
                write!(
                    f,
                    "子轨 {} 目标区间与片段 {} 发生重叠，当前策略拒绝覆盖",
                    track_id.0, clip_id.0
                )
            }
            Self::CrossfadeConstraintInvalid => {
                write!(f, "交叉淡化参数约束无效")
            }
            Self::NoEligibleChildren(id) => {
                write!(f, "文件夹轨 {} 下没有符合传播范围的可编辑子轨", id.0)
            }
            Self::AffectedTrackLimitExceeded { count, limit } => {
                write!(f, "受影响子轨数量 {} 超出上限 {}", count, limit)
            }
            Self::AffectedClipLimitExceeded { count, limit } => {
                write!(f, "受影响片段数量 {} 超出上限 {}", count, limit)
            }
            Self::DuplicateChildOwnership {
                track_id,
                existing_folder,
                duplicate_folder,
            } => {
                write!(
                    f,
                    "子轨 {} 同时归属于文件夹轨 {} 与 {}",
                    track_id.0, existing_folder.0, duplicate_folder.0
                )
            }
            Self::InvalidClipRange { track_id, clip_id } => {
                write!(f, "子轨 {} 中的片段 {} 区间无效", track_id.0, clip_id.0)
            }
        }
    }
}

impl std::error::Error for FolderEditError {}

pub struct FolderEditValidator;

impl FolderEditValidator {
    pub fn validate_and_plan(
        snapshot: &FolderEditSnapshot,
        req: &FolderEditRequest,
    ) -> Result<FolderEditValidationPlan, FolderEditError> {
        if snapshot.revision != req.base_revision {
            return Err(FolderEditError::RevisionConflict {
                expected: req.base_revision,
                actual: snapshot.revision,
            });
        }
        if !req.source_range.is_valid() {
            return Err(FolderEditError::InvalidSourceRange {
                start: req.source_range.start,
                end: req.source_range.end,
            });
        }
        if !req.crossfade.is_valid() {
            return Err(FolderEditError::CrossfadeConstraintInvalid);
        }

        let target_range = match req.op {
            FolderEditOp::Cut => None,
            FolderEditOp::Copy | FolderEditOp::Move => {
                let target_start = req
                    .target_start_tick
                    .ok_or(FolderEditError::MissingTargetStart)?;
                let shifted = req
                    .source_range
                    .shifted_to(target_start)
                    .ok_or(FolderEditError::TargetTickOverflow)?;
                if req.op == FolderEditOp::Move && shifted == req.source_range {
                    return Err(FolderEditError::NoOpSameRange);
                }
                Some(shifted)
            }
        };

        let root_folder = snapshot
            .folders
            .get(&req.folder_id)
            .ok_or(FolderEditError::FolderNotFound(req.folder_id))?;

        if root_folder.state != FolderTrackState::Collapsed {
            return Err(FolderEditError::FolderNotCollapsed(req.folder_id));
        }
        if root_folder.protection.is_protected() {
            return Err(FolderEditError::FolderProtected {
                folder_id: req.folder_id,
                protection: root_folder.protection,
            });
        }

        let visited_folders = Self::collect_target_folders(
            snapshot,
            req.folder_id,
            req.scope,
            root_folder.max_nesting_depth,
        )?;
        let candidate_tracks =
            Self::collect_candidate_tracks(snapshot, &visited_folders, req.scope)?;

        let mut child_plans = BTreeMap::new();
        let mut skipped_tracks = BTreeMap::new();
        let mut total_affected_clips = 0usize;
        let mut total_split_points = 0usize;
        let mut total_crossfade_windows = 0usize;
        let mut total_automation_points = 0usize;

        for track_id in candidate_tracks {
            let track = snapshot
                .tracks
                .get(&track_id)
                .ok_or(FolderEditError::ChildTrackNotFound(track_id))?;

            if req.scope == PropagationScope::SelectedChildrenOnly && !track.selected_for_edit {
                continue;
            }

            if track.protection.is_protected() {
                if req.allow_partial_locked_skip
                    || req.scope == PropagationScope::ActiveUnlockedOnly
                {
                    skipped_tracks.insert(
                        track_id,
                        FolderEditError::ChildTrackProtected {
                            track_id,
                            protection: track.protection,
                        },
                    );
                    continue;
                }
                return Err(FolderEditError::ChildTrackProtected {
                    track_id,
                    protection: track.protection,
                });
            }

            let plan = Self::plan_child_track(track, req, target_range)?;

            total_affected_clips = total_affected_clips.saturating_add(plan.affected_clips.len());
            total_split_points = total_split_points.saturating_add(plan.split_points.len());
            total_crossfade_windows =
                total_crossfade_windows.saturating_add(plan.crossfade_windows.len());
            total_automation_points =
                total_automation_points.saturating_add(plan.automation_points_in_range);

            child_plans.insert(track_id, plan);

            if child_plans.len() > req.max_affected_tracks {
                return Err(FolderEditError::AffectedTrackLimitExceeded {
                    count: child_plans.len(),
                    limit: req.max_affected_tracks,
                });
            }
            if total_affected_clips > req.max_affected_clips {
                return Err(FolderEditError::AffectedClipLimitExceeded {
                    count: total_affected_clips,
                    limit: req.max_affected_clips,
                });
            }
        }

        if child_plans.is_empty() {
            return Err(FolderEditError::NoEligibleChildren(req.folder_id));
        }

        let resulting_revision = snapshot
            .revision
            .checked_add(1)
            .ok_or(FolderEditError::TargetTickOverflow)?;

        let is_partial_skip = !skipped_tracks.is_empty();

        Ok(FolderEditValidationPlan {
            request_id: req.request_id,
            folder_id: req.folder_id,
            op: req.op,
            source_range: req.source_range,
            target_range,
            visited_folders,
            child_plans,
            skipped_tracks,
            overlap_resolution: req.overlap_resolution,
            propagate_automation: req.propagate_automation,
            total_affected_clips,
            total_split_points,
            total_crossfade_windows,
            total_automation_points,
            is_partial_skip,
            resulting_revision,
        })
    }

    pub fn apply_plan_preview(
        snapshot: &FolderEditSnapshot,
        plan: &FolderEditValidationPlan,
    ) -> Result<FolderEditSnapshot, FolderEditError> {
        let mut next = snapshot.clone();
        let mut next_id = next.next_clip_id().0;

        for (track_id, child_plan) in &plan.child_plans {
            let track = next
                .tracks
                .get_mut(track_id)
                .ok_or(FolderEditError::ChildTrackNotFound(*track_id))?;

            let mut extracted = Vec::new();
            let mut updated_clips = BTreeMap::new();

            for (clip_id, clip) in &track.clips {
                if !clip.range.is_valid() {
                    return Err(FolderEditError::InvalidClipRange {
                        track_id: *track_id,
                        clip_id: *clip_id,
                    });
                }
                if !clip.range.overlaps(plan.source_range) {
                    updated_clips.insert(*clip_id, clip.clone());
                    continue;
                }

                if let Some(inter) = clip.range.intersection(plan.source_range) {
                    let offset_delta = inter.start.saturating_sub(clip.range.start);
                    extracted.push(ChildClipRecord {
                        clip_id: *clip_id,
                        track_id: *track_id,
                        range: inter,
                        source_offset_ticks: clip.source_offset_ticks.saturating_add(offset_delta),
                        is_pinned: false,
                        is_muted: clip.is_muted,
                        edit_group: clip.edit_group,
                    });
                }

                match plan.op {
                    FolderEditOp::Copy => {
                        updated_clips.insert(*clip_id, clip.clone());
                    }
                    FolderEditOp::Cut | FolderEditOp::Move => {
                        if clip.range.start < plan.source_range.start {
                            let left = TickRange {
                                start: clip.range.start,
                                end: plan.source_range.start,
                            };
                            updated_clips.insert(
                                *clip_id,
                                ChildClipRecord {
                                    range: left,
                                    ..clip.clone()
                                },
                            );
                        }
                        if clip.range.end > plan.source_range.end {
                            let right_start = plan.source_range.end;
                            let right = TickRange {
                                start: right_start,
                                end: clip.range.end,
                            };
                            let right_offset = clip
                                .source_offset_ticks
                                .saturating_add(right_start.saturating_sub(clip.range.start));
                            let new_id = if clip.range.start < plan.source_range.start {
                                let id = ClipId(next_id);
                                next_id = next_id.saturating_add(1);
                                id
                            } else {
                                *clip_id
                            };
                            updated_clips.insert(
                                new_id,
                                ChildClipRecord {
                                    clip_id: new_id,
                                    range: right,
                                    source_offset_ticks: right_offset,
                                    ..clip.clone()
                                },
                            );
                        }
                    }
                }
            }

            if let Some(target_range) = plan.target_range {
                if matches!(
                    plan.overlap_resolution,
                    OverlapResolution::TrimExisting | OverlapResolution::OverwriteRange
                ) {
                    let mut trimmed = BTreeMap::new();
                    for (clip_id, clip) in updated_clips {
                        if !clip.range.overlaps(target_range) {
                            trimmed.insert(clip_id, clip);
                            continue;
                        }
                        if plan.overlap_resolution == OverlapResolution::OverwriteRange {
                            if clip.range.start < target_range.start {
                                trimmed.insert(
                                    clip_id,
                                    ChildClipRecord {
                                        range: TickRange {
                                            start: clip.range.start,
                                            end: target_range.start,
                                        },
                                        ..clip.clone()
                                    },
                                );
                            }
                            if clip.range.end > target_range.end {
                                let id = ClipId(next_id);
                                next_id = next_id.saturating_add(1);
                                trimmed.insert(
                                    id,
                                    ChildClipRecord {
                                        clip_id: id,
                                        range: TickRange {
                                            start: target_range.end,
                                            end: clip.range.end,
                                        },
                                        source_offset_ticks: clip
                                            .source_offset_ticks
                                            .saturating_add(
                                                target_range.end.saturating_sub(clip.range.start),
                                            ),
                                        ..clip.clone()
                                    },
                                );
                            }
                        } else if clip.range.start < target_range.start {
                            trimmed.insert(
                                clip_id,
                                ChildClipRecord {
                                    range: TickRange {
                                        start: clip.range.start,
                                        end: target_range.start,
                                    },
                                    ..clip
                                },
                            );
                        }
                    }
                    updated_clips = trimmed;
                }

                for piece in extracted {
                    let rel_start = piece.range.start.saturating_sub(plan.source_range.start);
                    let placed_start = target_range
                        .start
                        .checked_add(rel_start)
                        .ok_or(FolderEditError::TargetTickOverflow)?;
                    let placed_end = placed_start
                        .checked_add(piece.range.len())
                        .ok_or(FolderEditError::TargetTickOverflow)?;
                    let new_id = ClipId(next_id);
                    next_id = next_id.saturating_add(1);
                    updated_clips.insert(
                        new_id,
                        ChildClipRecord {
                            clip_id: new_id,
                            range: TickRange {
                                start: placed_start,
                                end: placed_end,
                            },
                            ..piece
                        },
                    );
                }
            }

            if plan.propagate_automation && child_plan.automation_points_in_range > 0 {
                let mut next_auto = BTreeSet::new();
                for pt in &track.automation_points {
                    let in_source = *pt >= plan.source_range.start && *pt < plan.source_range.end;
                    if !in_source {
                        next_auto.insert(*pt);
                    } else if plan.op == FolderEditOp::Copy {
                        next_auto.insert(*pt);
                    }
                    if in_source {
                        if let Some(target_range) = plan.target_range {
                            let rel = pt.saturating_sub(plan.source_range.start);
                            let dest = target_range
                                .start
                                .checked_add(rel)
                                .ok_or(FolderEditError::TargetTickOverflow)?;
                            next_auto.insert(dest);
                        }
                    }
                }
                track.automation_points = next_auto;
            }

            track.clips = updated_clips;
        }

        next.revision = plan.resulting_revision;
        Ok(next)
    }

    pub fn verify_source_duration_conservation(
        before: &FolderEditSnapshot,
        after: &FolderEditSnapshot,
        plan: &FolderEditValidationPlan,
    ) -> bool {
        for track_id in plan.child_plans.keys() {
            let Some(b_track) = before.tracks.get(track_id) else {
                return false;
            };
            let Some(a_track) = after.tracks.get(track_id) else {
                return false;
            };
            let b_total: u64 = b_track.clips.values().map(|c| c.range.len()).sum();
            let a_total: u64 = a_track.clips.values().map(|c| c.range.len()).sum();
            let cut_len: u64 = b_track
                .clips
                .values()
                .filter_map(|c| c.range.intersection(plan.source_range))
                .map(TickRange::len)
                .sum();

            match plan.op {
                FolderEditOp::Cut => {
                    if a_total != b_total.saturating_sub(cut_len) {
                        return false;
                    }
                }
                FolderEditOp::Copy => {
                    if plan.overlap_resolution == OverlapResolution::RejectOverlap
                        && a_total != b_total.saturating_add(cut_len)
                    {
                        return false;
                    }
                }
                FolderEditOp::Move => {
                    if plan.overlap_resolution == OverlapResolution::RejectOverlap
                        && a_total != b_total
                    {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn collect_target_folders(
        snapshot: &FolderEditSnapshot,
        root_id: FolderTrackId,
        scope: PropagationScope,
        max_depth: u8,
    ) -> Result<BTreeSet<FolderTrackId>, FolderEditError> {
        let mut visited = BTreeSet::new();
        let mut active_path = BTreeSet::new();
        let mut stack = vec![(root_id, 0u8, false)];

        while let Some((folder_id, depth, exiting)) = stack.pop() {
            if exiting {
                active_path.remove(&folder_id);
                continue;
            }
            if active_path.contains(&folder_id) {
                return Err(FolderEditError::CycleDetected(folder_id));
            }
            if depth > max_depth {
                return Err(FolderEditError::NestingDepthExceeded {
                    folder_id,
                    depth,
                    limit: max_depth,
                });
            }
            let node = snapshot
                .folders
                .get(&folder_id)
                .ok_or(FolderEditError::FolderNotFound(folder_id))?;

            visited.insert(folder_id);
            if scope == PropagationScope::AllDirectChildren {
                continue;
            }

            active_path.insert(folder_id);
            stack.push((folder_id, depth, true));
            for child_folder_id in node.child_folders.iter().rev() {
                stack.push((*child_folder_id, depth.saturating_add(1), false));
            }
        }

        Ok(visited)
    }

    fn collect_candidate_tracks(
        snapshot: &FolderEditSnapshot,
        visited_folders: &BTreeSet<FolderTrackId>,
        scope: PropagationScope,
    ) -> Result<BTreeSet<ChildTrackId>, FolderEditError> {
        let mut owners: BTreeMap<ChildTrackId, FolderTrackId> = BTreeMap::new();
        let mut candidates = BTreeSet::new();

        for folder_id in visited_folders {
            let folder = snapshot
                .folders
                .get(folder_id)
                .ok_or(FolderEditError::FolderNotFound(*folder_id))?;

            for track_id in &folder.direct_children {
                if let Some(existing) = owners.insert(*track_id, *folder_id) {
                    if existing != *folder_id {
                        return Err(FolderEditError::DuplicateChildOwnership {
                            track_id: *track_id,
                            existing_folder: existing,
                            duplicate_folder: *folder_id,
                        });
                    }
                }
                if scope == PropagationScope::SelectedChildrenOnly {
                    if let Some(track) = snapshot.tracks.get(track_id) {
                        if !track.selected_for_edit {
                            continue;
                        }
                    }
                }
                candidates.insert(*track_id);
            }
        }

        Ok(candidates)
    }

    fn plan_child_track(
        track: &ChildTrackRecord,
        req: &FolderEditRequest,
        target_range: Option<TickRange>,
    ) -> Result<ChildTrackEditPlan, FolderEditError> {
        let mut affected_clips = BTreeSet::new();
        let mut split_points = BTreeSet::new();
        let mut overlap_clip_ids = BTreeSet::new();
        let mut crossfade_windows = BTreeMap::new();
        let mut copied_clip_count = 0usize;
        let mut cut_clip_count = 0usize;

        for (clip_id, clip) in &track.clips {
            if !clip.range.is_valid() {
                return Err(FolderEditError::InvalidClipRange {
                    track_id: track.track_id,
                    clip_id: *clip_id,
                });
            }

            if clip.range.overlaps(req.source_range) {
                if clip.is_pinned && matches!(req.op, FolderEditOp::Cut | FolderEditOp::Move) {
                    return Err(FolderEditError::PinnedClipBlocked {
                        track_id: track.track_id,
                        clip_id: *clip_id,
                    });
                }
                affected_clips.insert(*clip_id);

                if clip.range.contains_point(req.source_range.start) {
                    split_points.insert(req.source_range.start);
                }
                if clip.range.contains_point(req.source_range.end) {
                    split_points.insert(req.source_range.end);
                }

                match req.op {
                    FolderEditOp::Cut => {
                        cut_clip_count = cut_clip_count.saturating_add(1);
                    }
                    FolderEditOp::Copy => {
                        copied_clip_count = copied_clip_count.saturating_add(1);
                    }
                    FolderEditOp::Move => {
                        cut_clip_count = cut_clip_count.saturating_add(1);
                        copied_clip_count = copied_clip_count.saturating_add(1);
                    }
                }
            }

            if let Some(target) = target_range {
                let is_self_moved =
                    req.op == FolderEditOp::Move && clip.range.overlaps(req.source_range);
                if !is_self_moved && clip.range.overlaps(target) {
                    if clip.is_pinned {
                        return Err(FolderEditError::PinnedClipBlocked {
                            track_id: track.track_id,
                            clip_id: *clip_id,
                        });
                    }
                    overlap_clip_ids.insert(*clip_id);
                    match req.overlap_resolution {
                        OverlapResolution::RejectOverlap => {
                            return Err(FolderEditError::OverlapRejected {
                                track_id: track.track_id,
                                clip_id: *clip_id,
                            });
                        }
                        OverlapResolution::AutoCrossfade => {
                            let inter_len = clip
                                .range
                                .intersection(target)
                                .map(TickRange::len)
                                .unwrap_or(0);
                            let fade = req.crossfade.clamped_duration(inter_len, clip.range.len());
                            crossfade_windows.insert(*clip_id, fade);
                        }
                        OverlapResolution::TrimExisting | OverlapResolution::OverwriteRange => {}
                    }
                }
            }
        }

        let automation_points_in_range = if req.propagate_automation {
            track
                .automation_points
                .range(req.source_range.start..req.source_range.end)
                .count()
        } else {
            0
        };

        Ok(ChildTrackEditPlan {
            track_id: track.track_id,
            op: req.op,
            affected_clips,
            split_points,
            overlap_clip_ids,
            crossfade_windows,
            automation_points_in_range,
            copied_clip_count,
            cut_clip_count,
        })
    }
}

#[cfg(test)]
mod tests;
