use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroupId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineSpan {
    pub start_sample: u64,
    pub end_sample: u64,
}

impl TimelineSpan {
    pub fn new(start_sample: u64, end_sample: u64) -> Result<Self, FolderEditError> {
        if start_sample >= end_sample {
            return Err(FolderEditError::InvalidSpan {
                start: start_sample,
                end: end_sample,
            });
        }
        Ok(Self {
            start_sample,
            end_sample,
        })
    }

    pub fn duration(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn contains_cut(&self, cut_sample: u64) -> bool {
        self.start_sample < cut_sample && cut_sample < self.end_sample
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.start_sample < other.end_sample && other.start_sample < self.end_sample
    }

    pub fn merge(&self, other: &Self) -> Self {
        Self {
            start_sample: self.start_sample.min(other.start_sample),
            end_sample: self.end_sample.max(other.end_sample),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FadeSpec {
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipNode {
    pub id: ClipId,
    pub track_id: TrackId,
    pub span: TimelineSpan,
    pub source_offset_samples: u64,
    pub fade: FadeSpec,
    pub phase_anchor_sample: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind {
    Folder,
    Audio,
    Midi,
    Instrument,
    Bus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackNode {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    pub parent_id: Option<TrackId>,
    pub child_ids: Vec<TrackId>,
    pub collapsed: bool,
    pub locked: bool,
    pub hidden: bool,
    pub group_id: Option<GroupId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectedTrackPolicy {
    Block,
    Skip,
    IncludeReadOnlySnapshot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderTreePolicy {
    pub max_depth: usize,
    pub include_hidden_in_overview: bool,
    pub include_locked_in_overview: bool,
    pub default_locked_policy: ProtectedTrackPolicy,
    pub default_hidden_policy: ProtectedTrackPolicy,
}

impl Default for FolderTreePolicy {
    fn default() -> Self {
        Self {
            max_depth: 8,
            include_hidden_in_overview: false,
            include_locked_in_overview: true,
            default_locked_policy: ProtectedTrackPolicy::Block,
            default_hidden_policy: ProtectedTrackPolicy::Skip,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverviewClipRange {
    pub folder_id: TrackId,
    pub span: TimelineSpan,
    pub source_clip_count: usize,
    pub included_track_ids: Vec<TrackId>,
    pub skipped_hidden_track_ids: Vec<TrackId>,
    pub skipped_locked_track_ids: Vec<TrackId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupEditKind {
    Split {
        cut_sample: u64,
    },
    Move {
        delta_samples: i64,
    },
    TrimStart {
        new_start_sample: u64,
    },
    TrimEnd {
        new_end_sample: u64,
    },
    Fade {
        fade_in_samples: u64,
        fade_out_samples: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupEditRequest {
    pub group_id: GroupId,
    pub initiator_track_id: TrackId,
    pub target_span: TimelineSpan,
    pub operation: GroupEditKind,
    pub locked_policy: ProtectedTrackPolicy,
    pub hidden_policy: ProtectedTrackPolicy,
    pub phase_lock_enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipActionKind {
    Split {
        left_clip_id: ClipId,
        right_clip_id: ClipId,
        cut_sample: u64,
    },
    Moved {
        old_start: u64,
        new_start: u64,
        old_end: u64,
        new_end: u64,
    },
    TrimmedStart {
        old_start: u64,
        new_start: u64,
        new_source_offset: u64,
    },
    TrimmedEnd {
        old_end: u64,
        new_end: u64,
    },
    FadeUpdated {
        fade_in_samples: u64,
        fade_out_samples: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipEditAction {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub action: ClipActionKind,
    pub preserved_offset_delta: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    Locked,
    Hidden,
    LockedAndHidden,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedTrackRecord {
    pub track_id: TrackId,
    pub reason: SkipReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhaseDriftReport {
    pub max_drift_samples: u64,
    pub reference_track_id: TrackId,
    pub pair_deltas_before: BTreeMap<TrackId, i128>,
    pub pair_deltas_after: BTreeMap<TrackId, i128>,
    pub zero_drift: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupEditPlan {
    pub group_id: GroupId,
    pub actions: Vec<ClipEditAction>,
    pub skipped_tracks: Vec<SkippedTrackRecord>,
    pub phase_report: Option<PhaseDriftReport>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderEditError {
    InvalidSpan {
        start: u64,
        end: u64,
    },
    TrackNotFound(TrackId),
    NotAFolder(TrackId),
    DuplicateTrack(TrackId),
    DuplicateClip(ClipId),
    ParentNotFound {
        track_id: TrackId,
        parent_id: TrackId,
    },
    CycleDetected {
        track_id: TrackId,
    },
    MaxDepthExceeded {
        track_id: TrackId,
        depth: usize,
        max_depth: usize,
    },
    GroupNotFound(GroupId),
    TrackNotInGroup {
        track_id: TrackId,
        group_id: GroupId,
    },
    BlockedByLockedTrack {
        track_id: TrackId,
    },
    BlockedByHiddenTrack {
        track_id: TrackId,
    },
    BlockedByProtectedTrack {
        track_id: TrackId,
    },
    PhaseDriftDetected {
        track_id: TrackId,
        drift_samples: u64,
    },
    MoveUnderflow {
        clip_id: ClipId,
        start: u64,
        delta: i64,
    },
    MoveOverflow {
        clip_id: ClipId,
        end: u64,
        delta: i64,
    },
    InvalidTrimRange {
        clip_id: ClipId,
        new_start: u64,
        new_end: u64,
    },
    FadeExceedsDuration {
        clip_id: ClipId,
        fade_total: u64,
        duration: u64,
    },
    CutOutOfRange {
        clip_id: ClipId,
        cut_sample: u64,
        start: u64,
        end: u64,
    },
    NoEditableClips {
        group_id: GroupId,
    },
    EmptyFolderOverview {
        folder_id: TrackId,
    },
    SourceOffsetUnderflow {
        clip_id: ClipId,
    },
    ClipIdOverflow,
}

impl fmt::Display for FolderEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpan { start, end } => {
                write!(f, "时间范围无效：起点 {start} 必须小于终点 {end}")
            }
            Self::TrackNotFound(id) => write!(f, "未找到音轨 {}", id.0),
            Self::NotAFolder(id) => write!(f, "音轨 {} 不是文件夹音轨", id.0),
            Self::DuplicateTrack(id) => write!(f, "音轨 {} 重复注册", id.0),
            Self::DuplicateClip(id) => write!(f, "片段 {} 重复注册", id.0),
            Self::ParentNotFound {
                track_id,
                parent_id,
            } => write!(
                f,
                "音轨 {} 指向不存在的父级文件夹 {}",
                track_id.0, parent_id.0
            ),
            Self::CycleDetected { track_id } => {
                write!(f, "检测到文件夹层级循环引用，涉及音轨 {}", track_id.0)
            }
            Self::MaxDepthExceeded {
                track_id,
                depth,
                max_depth,
            } => write!(
                f,
                "音轨 {} 层级深度 {depth} 超过最大允许深度 {max_depth}",
                track_id.0
            ),
            Self::GroupNotFound(id) => write!(f, "未找到编辑群组 {}", id.0),
            Self::TrackNotInGroup { track_id, group_id } => {
                write!(f, "音轨 {} 不属于编辑群组 {}", track_id.0, group_id.0)
            }
            Self::BlockedByLockedTrack { track_id } => {
                write!(f, "群组编辑被已锁定子轨 {} 阻断", track_id.0)
            }
            Self::BlockedByHiddenTrack { track_id } => {
                write!(f, "群组编辑被已隐藏子轨 {} 阻断", track_id.0)
            }
            Self::BlockedByProtectedTrack { track_id } => {
                write!(f, "群组编辑被已锁定且隐藏的子轨 {} 阻断", track_id.0)
            }
            Self::PhaseDriftDetected {
                track_id,
                drift_samples,
            } => write!(
                f,
                "相位锁定校验失败：音轨 {} 产生 {drift_samples} 采样点漂移",
                track_id.0
            ),
            Self::MoveUnderflow {
                clip_id,
                start,
                delta,
            } => write!(
                f,
                "片段 {} 移动后起点越界下溢：起点 {start}，偏移 {delta}",
                clip_id.0
            ),
            Self::MoveOverflow {
                clip_id,
                end,
                delta,
            } => write!(
                f,
                "片段 {} 移动后终点越界上溢：终点 {end}，偏移 {delta}",
                clip_id.0
            ),
            Self::InvalidTrimRange {
                clip_id,
                new_start,
                new_end,
            } => write!(
                f,
                "片段 {} 修剪范围无效：新起点 {new_start}，新终点 {new_end}",
                clip_id.0
            ),
            Self::FadeExceedsDuration {
                clip_id,
                fade_total,
                duration,
            } => write!(
                f,
                "片段 {} 淡变总长度 {fade_total} 超过片段时长 {duration}",
                clip_id.0
            ),
            Self::CutOutOfRange {
                clip_id,
                cut_sample,
                start,
                end,
            } => write!(
                f,
                "片段 {} 切割位置 {cut_sample} 不在有效区间 ({start}, {end}) 内",
                clip_id.0
            ),
            Self::NoEditableClips { group_id } => {
                write!(f, "编辑群组 {} 在目标范围内没有可编辑片段", group_id.0)
            }
            Self::EmptyFolderOverview { folder_id } => {
                write!(
                    f,
                    "文件夹音轨 {} 下没有可用于聚合概览的有效片段",
                    folder_id.0
                )
            }
            Self::SourceOffsetUnderflow { clip_id } => {
                write!(f, "片段 {} 向左修剪时源素材偏移发生下溢", clip_id.0)
            }
            Self::ClipIdOverflow => write!(f, "新片段编号生成发生上溢"),
        }
    }
}

impl std::error::Error for FolderEditError {}

#[derive(Clone, Debug)]
pub struct FolderTrackProject {
    tracks: BTreeMap<TrackId, TrackNode>,
    clips: BTreeMap<ClipId, ClipNode>,
    groups: BTreeMap<GroupId, BTreeSet<TrackId>>,
    next_clip_id: u64,
    policy: FolderTreePolicy,
}

impl FolderTrackProject {
    pub fn new(policy: FolderTreePolicy) -> Self {
        Self {
            tracks: BTreeMap::new(),
            clips: BTreeMap::new(),
            groups: BTreeMap::new(),
            next_clip_id: 10_000,
            policy,
        }
    }

    pub fn add_track(&mut self, track: TrackNode) -> Result<(), FolderEditError> {
        if self.tracks.contains_key(&track.id) {
            return Err(FolderEditError::DuplicateTrack(track.id));
        }
        let id = track.id;
        let group_id = track.group_id;
        self.tracks.insert(id, track);
        if let Some(gid) = group_id {
            self.groups.entry(gid).or_default().insert(id);
        }
        Ok(())
    }

    pub fn add_clip(&mut self, clip: ClipNode) -> Result<(), FolderEditError> {
        if !self.tracks.contains_key(&clip.track_id) {
            return Err(FolderEditError::TrackNotFound(clip.track_id));
        }
        if self.clips.contains_key(&clip.id) {
            return Err(FolderEditError::DuplicateClip(clip.id));
        }
        let next_candidate = clip.id.0.saturating_add(1);
        if next_candidate > self.next_clip_id {
            self.next_clip_id = next_candidate;
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    pub fn track(&self, track_id: TrackId) -> Option<&TrackNode> {
        self.tracks.get(&track_id)
    }

    pub fn clip(&self, clip_id: ClipId) -> Option<&ClipNode> {
        self.clips.get(&clip_id)
    }

    pub fn clips_on_track(&self, track_id: TrackId) -> Vec<&ClipNode> {
        self.clips
            .values()
            .filter(|clip| clip.track_id == track_id)
            .collect()
    }

    pub fn set_track_locked(
        &mut self,
        track_id: TrackId,
        locked: bool,
    ) -> Result<(), FolderEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderEditError::TrackNotFound(track_id))?;
        track.locked = locked;
        Ok(())
    }

    pub fn set_track_hidden(
        &mut self,
        track_id: TrackId,
        hidden: bool,
    ) -> Result<(), FolderEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderEditError::TrackNotFound(track_id))?;
        track.hidden = hidden;
        Ok(())
    }

    pub fn set_folder_collapsed(
        &mut self,
        folder_id: TrackId,
        collapsed: bool,
    ) -> Result<(), FolderEditError> {
        let track = self
            .tracks
            .get_mut(&folder_id)
            .ok_or(FolderEditError::TrackNotFound(folder_id))?;
        if track.kind != TrackKind::Folder {
            return Err(FolderEditError::NotAFolder(folder_id));
        }
        track.collapsed = collapsed;
        Ok(())
    }

    pub fn register_group_member(
        &mut self,
        group_id: GroupId,
        track_id: TrackId,
    ) -> Result<(), FolderEditError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(FolderEditError::TrackNotFound(track_id))?;
        track.group_id = Some(group_id);
        self.groups.entry(group_id).or_default().insert(track_id);
        Ok(())
    }

    pub fn validate_hierarchy(&self) -> Result<usize, FolderEditError> {
        let mut max_seen_depth = 0usize;

        for track in self.tracks.values() {
            let mut depth = 0usize;
            let mut visited = BTreeSet::new();
            visited.insert(track.id);
            let mut current_parent = track.parent_id;

            while let Some(pid) = current_parent {
                if !visited.insert(pid) {
                    return Err(FolderEditError::CycleDetected { track_id: pid });
                }
                let parent = self
                    .tracks
                    .get(&pid)
                    .ok_or(FolderEditError::ParentNotFound {
                        track_id: track.id,
                        parent_id: pid,
                    })?;
                if parent.kind != TrackKind::Folder {
                    return Err(FolderEditError::NotAFolder(pid));
                }
                depth = depth.saturating_add(1);
                if depth > self.policy.max_depth {
                    return Err(FolderEditError::MaxDepthExceeded {
                        track_id: track.id,
                        depth,
                        max_depth: self.policy.max_depth,
                    });
                }
                current_parent = parent.parent_id;
            }

            if depth > max_seen_depth {
                max_seen_depth = depth;
            }
        }

        for track in self.tracks.values() {
            if !track.child_ids.is_empty() && track.kind != TrackKind::Folder {
                return Err(FolderEditError::NotAFolder(track.id));
            }
            for &cid in &track.child_ids {
                if !self.tracks.contains_key(&cid) {
                    return Err(FolderEditError::TrackNotFound(cid));
                }
            }
        }

        Ok(max_seen_depth)
    }

    pub fn collect_descendants(&self, folder_id: TrackId) -> Result<Vec<TrackId>, FolderEditError> {
        self.validate_hierarchy()?;
        let root = self
            .tracks
            .get(&folder_id)
            .ok_or(FolderEditError::TrackNotFound(folder_id))?;
        if root.kind != TrackKind::Folder {
            return Err(FolderEditError::NotAFolder(folder_id));
        }

        let mut children_by_parent: BTreeMap<TrackId, BTreeSet<TrackId>> = BTreeMap::new();
        for track in self.tracks.values() {
            if let Some(pid) = track.parent_id {
                children_by_parent.entry(pid).or_default().insert(track.id);
            }
            for &cid in &track.child_ids {
                children_by_parent.entry(track.id).or_default().insert(cid);
            }
        }

        let mut result = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(folder_id);
        let mut stack: Vec<(TrackId, usize)> = Vec::new();
        stack.push((folder_id, 0));

        while let Some((current, depth)) = stack.pop() {
            if current != folder_id {
                result.push(current);
            }
            if let Some(children) = children_by_parent.get(&current) {
                for &child_id in children.iter().rev() {
                    if !visited.insert(child_id) {
                        return Err(FolderEditError::CycleDetected { track_id: child_id });
                    }
                    let next_depth = depth.saturating_add(1);
                    if next_depth > self.policy.max_depth {
                        return Err(FolderEditError::MaxDepthExceeded {
                            track_id: child_id,
                            depth: next_depth,
                            max_depth: self.policy.max_depth,
                        });
                    }
                    stack.push((child_id, next_depth));
                }
            }
        }

        Ok(result)
    }

    pub fn visible_tracks(&self) -> Result<Vec<TrackId>, FolderEditError> {
        self.validate_hierarchy()?;
        let mut visible = Vec::new();

        for track in self.tracks.values() {
            if track.hidden {
                continue;
            }
            let mut hidden_by_ancestor = false;
            let mut cursor = track.parent_id;
            while let Some(pid) = cursor {
                let parent = self
                    .tracks
                    .get(&pid)
                    .ok_or(FolderEditError::ParentNotFound {
                        track_id: track.id,
                        parent_id: pid,
                    })?;
                if parent.hidden || parent.collapsed {
                    hidden_by_ancestor = true;
                    break;
                }
                cursor = parent.parent_id;
            }
            if !hidden_by_ancestor {
                visible.push(track.id);
            }
        }

        Ok(visible)
    }

    pub fn aggregate_folder_overview(
        &self,
        folder_id: TrackId,
    ) -> Result<OverviewClipRange, FolderEditError> {
        let descendants = self.collect_descendants(folder_id)?;
        let mut aggregated: Option<TimelineSpan> = None;
        let mut source_clip_count = 0usize;
        let mut included_track_ids = Vec::new();
        let mut skipped_hidden_track_ids = Vec::new();
        let mut skipped_locked_track_ids = Vec::new();

        for track_id in descendants {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(FolderEditError::TrackNotFound(track_id))?;
            if track.kind == TrackKind::Folder {
                continue;
            }
            if track.hidden && !self.policy.include_hidden_in_overview {
                skipped_hidden_track_ids.push(track_id);
                continue;
            }
            if track.locked && !self.policy.include_locked_in_overview {
                skipped_locked_track_ids.push(track_id);
                continue;
            }

            let track_clips: Vec<&ClipNode> = self.clips_on_track(track_id);
            if track_clips.is_empty() {
                continue;
            }

            included_track_ids.push(track_id);
            for clip in track_clips {
                source_clip_count = source_clip_count.saturating_add(1);
                aggregated = match aggregated {
                    None => Some(clip.span),
                    Some(span) => Some(span.merge(&clip.span)),
                };
            }
        }

        let span = aggregated.ok_or(FolderEditError::EmptyFolderOverview { folder_id })?;
        Ok(OverviewClipRange {
            folder_id,
            span,
            source_clip_count,
            included_track_ids,
            skipped_hidden_track_ids,
            skipped_locked_track_ids,
        })
    }

    pub fn plan_group_edit(
        &self,
        request: &GroupEditRequest,
    ) -> Result<GroupEditPlan, FolderEditError> {
        self.validate_hierarchy()?;
        let members = self
            .groups
            .get(&request.group_id)
            .ok_or(FolderEditError::GroupNotFound(request.group_id))?;

        if !members.contains(&request.initiator_track_id) {
            return Err(FolderEditError::TrackNotInGroup {
                track_id: request.initiator_track_id,
                group_id: request.group_id,
            });
        }

        let mut editable_tracks = Vec::new();
        let mut skipped_tracks = Vec::new();

        for &track_id in members {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(FolderEditError::TrackNotFound(track_id))?;
            if track.locked && track.hidden {
                if request.locked_policy == ProtectedTrackPolicy::Block
                    || request.hidden_policy == ProtectedTrackPolicy::Block
                {
                    return Err(FolderEditError::BlockedByProtectedTrack { track_id });
                }
                skipped_tracks.push(SkippedTrackRecord {
                    track_id,
                    reason: SkipReason::LockedAndHidden,
                });
                continue;
            }
            if track.locked {
                if request.locked_policy == ProtectedTrackPolicy::Block {
                    return Err(FolderEditError::BlockedByLockedTrack { track_id });
                }
                skipped_tracks.push(SkippedTrackRecord {
                    track_id,
                    reason: SkipReason::Locked,
                });
                continue;
            }
            if track.hidden {
                if request.hidden_policy == ProtectedTrackPolicy::Block {
                    return Err(FolderEditError::BlockedByHiddenTrack { track_id });
                }
                skipped_tracks.push(SkippedTrackRecord {
                    track_id,
                    reason: SkipReason::Hidden,
                });
                continue;
            }
            editable_tracks.push(track_id);
        }

        let mut simulated_clips = self.clips.clone();
        let mut simulated_next_id = self.next_clip_id;
        let mut actions = Vec::new();
        let mut reference_anchor_before: BTreeMap<TrackId, i128> = BTreeMap::new();
        let mut reference_anchor_after: BTreeMap<TrackId, i128> = BTreeMap::new();

        for &track_id in &editable_tracks {
            let target_clip_ids: Vec<ClipId> = self
                .clips
                .values()
                .filter(|clip| {
                    clip.track_id == track_id && clip.span.intersects(&request.target_span)
                })
                .map(|clip| clip.id)
                .collect();

            for clip_id in target_clip_ids {
                let clip = self
                    .clips
                    .get(&clip_id)
                    .ok_or(FolderEditError::NoEditableClips {
                        group_id: request.group_id,
                    })?;
                reference_anchor_before
                    .entry(track_id)
                    .or_insert(i128::from(clip.phase_anchor_sample));

                let action = compute_clip_action(
                    clip,
                    request.operation,
                    &mut simulated_clips,
                    &mut simulated_next_id,
                )?;
                let updated_clip =
                    simulated_clips
                        .get(&clip_id)
                        .ok_or(FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        })?;
                reference_anchor_after
                    .entry(track_id)
                    .or_insert(i128::from(updated_clip.phase_anchor_sample));
                actions.push(action);
            }
        }

        if actions.is_empty() {
            return Err(FolderEditError::NoEditableClips {
                group_id: request.group_id,
            });
        }

        let phase_report = if request.phase_lock_enabled {
            let report =
                build_phase_drift_report(&reference_anchor_before, &reference_anchor_after)?;
            if !report.zero_drift {
                let drifted_track = match find_drifted_track(&report) {
                    Some(id) => id,
                    None => request.initiator_track_id,
                };
                return Err(FolderEditError::PhaseDriftDetected {
                    track_id: drifted_track,
                    drift_samples: report.max_drift_samples,
                });
            }
            Some(report)
        } else {
            None
        };

        Ok(GroupEditPlan {
            group_id: request.group_id,
            actions,
            skipped_tracks,
            phase_report,
        })
    }

    pub fn apply_group_edit(
        &mut self,
        request: &GroupEditRequest,
    ) -> Result<GroupEditPlan, FolderEditError> {
        let plan = self.plan_group_edit(request)?;

        for action in &plan.actions {
            match action.action {
                ClipActionKind::Split {
                    right_clip_id,
                    cut_sample,
                    ..
                } => {
                    let existing = self.clips.get_mut(&action.clip_id).ok_or(
                        FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        },
                    )?;
                    let old_end = existing.span.end_sample;
                    let left_duration = cut_sample.saturating_sub(existing.span.start_sample);
                    let right_clip = ClipNode {
                        id: right_clip_id,
                        track_id: existing.track_id,
                        span: TimelineSpan::new(cut_sample, old_end)?,
                        source_offset_samples: existing
                            .source_offset_samples
                            .saturating_add(left_duration),
                        fade: FadeSpec {
                            fade_in_samples: 0,
                            fade_out_samples: existing
                                .fade
                                .fade_out_samples
                                .min(old_end.saturating_sub(cut_sample)),
                        },
                        phase_anchor_sample: existing
                            .phase_anchor_sample
                            .saturating_add(left_duration),
                    };
                    existing.span.end_sample = cut_sample;
                    existing.fade.fade_out_samples = 0;
                    existing.fade.fade_in_samples =
                        existing.fade.fade_in_samples.min(left_duration);
                    if right_clip_id.0 >= self.next_clip_id {
                        self.next_clip_id = right_clip_id.0.saturating_add(1);
                    }
                    self.clips.insert(right_clip_id, right_clip);
                }
                ClipActionKind::Moved {
                    new_start,
                    new_end,
                    old_start,
                    ..
                } => {
                    let existing = self.clips.get_mut(&action.clip_id).ok_or(
                        FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        },
                    )?;
                    let delta = i128::from(new_start) - i128::from(old_start);
                    let new_anchor = i128::from(existing.phase_anchor_sample) + delta;
                    existing.span = TimelineSpan::new(new_start, new_end)?;
                    existing.phase_anchor_sample = new_anchor as u64;
                }
                ClipActionKind::TrimmedStart {
                    new_start,
                    new_source_offset,
                    old_start,
                } => {
                    let existing = self.clips.get_mut(&action.clip_id).ok_or(
                        FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        },
                    )?;
                    let delta = i128::from(new_start) - i128::from(old_start);
                    let new_anchor = i128::from(existing.phase_anchor_sample) + delta;
                    existing.span.start_sample = new_start;
                    existing.source_offset_samples = new_source_offset;
                    existing.phase_anchor_sample = new_anchor as u64;
                    let duration = existing.span.duration();
                    if existing
                        .fade
                        .fade_in_samples
                        .saturating_add(existing.fade.fade_out_samples)
                        > duration
                    {
                        existing.fade.fade_in_samples = existing.fade.fade_in_samples.min(duration);
                        existing.fade.fade_out_samples = existing
                            .fade
                            .fade_out_samples
                            .min(duration.saturating_sub(existing.fade.fade_in_samples));
                    }
                }
                ClipActionKind::TrimmedEnd { new_end, .. } => {
                    let existing = self.clips.get_mut(&action.clip_id).ok_or(
                        FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        },
                    )?;
                    existing.span.end_sample = new_end;
                    let duration = existing.span.duration();
                    if existing
                        .fade
                        .fade_in_samples
                        .saturating_add(existing.fade.fade_out_samples)
                        > duration
                    {
                        existing.fade.fade_out_samples =
                            existing.fade.fade_out_samples.min(duration);
                        existing.fade.fade_in_samples = existing
                            .fade
                            .fade_in_samples
                            .min(duration.saturating_sub(existing.fade.fade_out_samples));
                    }
                }
                ClipActionKind::FadeUpdated {
                    fade_in_samples,
                    fade_out_samples,
                } => {
                    let existing = self.clips.get_mut(&action.clip_id).ok_or(
                        FolderEditError::NoEditableClips {
                            group_id: request.group_id,
                        },
                    )?;
                    existing.fade = FadeSpec {
                        fade_in_samples,
                        fade_out_samples,
                    };
                }
            }
        }

        Ok(plan)
    }
}

fn compute_clip_action(
    clip: &ClipNode,
    operation: GroupEditKind,
    simulated_clips: &mut BTreeMap<ClipId, ClipNode>,
    next_clip_id: &mut u64,
) -> Result<ClipEditAction, FolderEditError> {
    match operation {
        GroupEditKind::Split { cut_sample } => {
            if !clip.span.contains_cut(cut_sample) {
                return Err(FolderEditError::CutOutOfRange {
                    clip_id: clip.id,
                    cut_sample,
                    start: clip.span.start_sample,
                    end: clip.span.end_sample,
                });
            }
            let right_id = ClipId(*next_clip_id);
            *next_clip_id = next_clip_id
                .checked_add(1)
                .ok_or(FolderEditError::ClipIdOverflow)?;
            let left_duration = cut_sample.saturating_sub(clip.span.start_sample);
            let mut left_clip = clip.clone();
            left_clip.span.end_sample = cut_sample;
            left_clip.fade.fade_out_samples = 0;
            let right_clip = ClipNode {
                id: right_id,
                track_id: clip.track_id,
                span: TimelineSpan::new(cut_sample, clip.span.end_sample)?,
                source_offset_samples: clip.source_offset_samples.saturating_add(left_duration),
                fade: FadeSpec {
                    fade_in_samples: 0,
                    fade_out_samples: clip
                        .fade
                        .fade_out_samples
                        .min(clip.span.end_sample.saturating_sub(cut_sample)),
                },
                phase_anchor_sample: clip.phase_anchor_sample.saturating_add(left_duration),
            };
            simulated_clips.insert(clip.id, left_clip);
            simulated_clips.insert(right_id, right_clip);
            Ok(ClipEditAction {
                track_id: clip.track_id,
                clip_id: clip.id,
                action: ClipActionKind::Split {
                    left_clip_id: clip.id,
                    right_clip_id: right_id,
                    cut_sample,
                },
                preserved_offset_delta: 0,
            })
        }
        GroupEditKind::Move { delta_samples } => {
            let new_start = checked_shift(clip.span.start_sample, delta_samples).ok_or(
                FolderEditError::MoveUnderflow {
                    clip_id: clip.id,
                    start: clip.span.start_sample,
                    delta: delta_samples,
                },
            )?;
            let new_end = checked_shift(clip.span.end_sample, delta_samples).ok_or(
                FolderEditError::MoveOverflow {
                    clip_id: clip.id,
                    end: clip.span.end_sample,
                    delta: delta_samples,
                },
            )?;
            let new_anchor = checked_shift(clip.phase_anchor_sample, delta_samples).ok_or(
                FolderEditError::MoveUnderflow {
                    clip_id: clip.id,
                    start: clip.phase_anchor_sample,
                    delta: delta_samples,
                },
            )?;
            let mut moved = clip.clone();
            moved.span = TimelineSpan::new(new_start, new_end)?;
            moved.phase_anchor_sample = new_anchor;
            simulated_clips.insert(clip.id, moved);
            Ok(ClipEditAction {
                track_id: clip.track_id,
                clip_id: clip.id,
                action: ClipActionKind::Moved {
                    old_start: clip.span.start_sample,
                    new_start,
                    old_end: clip.span.end_sample,
                    new_end,
                },
                preserved_offset_delta: 0,
            })
        }
        GroupEditKind::TrimStart { new_start_sample } => {
            if new_start_sample >= clip.span.end_sample {
                return Err(FolderEditError::InvalidTrimRange {
                    clip_id: clip.id,
                    new_start: new_start_sample,
                    new_end: clip.span.end_sample,
                });
            }
            let shift = i128::from(new_start_sample) - i128::from(clip.span.start_sample);
            let new_source_offset_i128 = i128::from(clip.source_offset_samples) + shift;
            if new_source_offset_i128 < 0 {
                return Err(FolderEditError::SourceOffsetUnderflow { clip_id: clip.id });
            }
            let new_anchor_i128 = i128::from(clip.phase_anchor_sample) + shift;
            if new_anchor_i128 < 0 {
                return Err(FolderEditError::SourceOffsetUnderflow { clip_id: clip.id });
            }
            let new_source_offset = new_source_offset_i128 as u64;
            let mut trimmed = clip.clone();
            trimmed.span.start_sample = new_start_sample;
            trimmed.source_offset_samples = new_source_offset;
            trimmed.phase_anchor_sample = new_anchor_i128 as u64;
            simulated_clips.insert(clip.id, trimmed);
            Ok(ClipEditAction {
                track_id: clip.track_id,
                clip_id: clip.id,
                action: ClipActionKind::TrimmedStart {
                    old_start: clip.span.start_sample,
                    new_start: new_start_sample,
                    new_source_offset,
                },
                preserved_offset_delta: 0,
            })
        }
        GroupEditKind::TrimEnd { new_end_sample } => {
            if new_end_sample <= clip.span.start_sample {
                return Err(FolderEditError::InvalidTrimRange {
                    clip_id: clip.id,
                    new_start: clip.span.start_sample,
                    new_end: new_end_sample,
                });
            }
            let mut trimmed = clip.clone();
            trimmed.span.end_sample = new_end_sample;
            simulated_clips.insert(clip.id, trimmed);
            Ok(ClipEditAction {
                track_id: clip.track_id,
                clip_id: clip.id,
                action: ClipActionKind::TrimmedEnd {
                    old_end: clip.span.end_sample,
                    new_end: new_end_sample,
                },
                preserved_offset_delta: 0,
            })
        }
        GroupEditKind::Fade {
            fade_in_samples,
            fade_out_samples,
        } => {
            let fade_total = fade_in_samples.saturating_add(fade_out_samples);
            let duration = clip.span.duration();
            if fade_total > duration {
                return Err(FolderEditError::FadeExceedsDuration {
                    clip_id: clip.id,
                    fade_total,
                    duration,
                });
            }
            let mut faded = clip.clone();
            faded.fade = FadeSpec {
                fade_in_samples,
                fade_out_samples,
            };
            simulated_clips.insert(clip.id, faded);
            Ok(ClipEditAction {
                track_id: clip.track_id,
                clip_id: clip.id,
                action: ClipActionKind::FadeUpdated {
                    fade_in_samples,
                    fade_out_samples,
                },
                preserved_offset_delta: 0,
            })
        }
    }
}

fn checked_shift(base: u64, delta: i64) -> Option<u64> {
    if delta >= 0 {
        base.checked_add(delta as u64)
    } else {
        base.checked_sub(delta.unsigned_abs())
    }
}

fn build_phase_drift_report(
    before: &BTreeMap<TrackId, i128>,
    after: &BTreeMap<TrackId, i128>,
) -> Result<PhaseDriftReport, FolderEditError> {
    let (&reference_track_id, &ref_before) =
        before
            .iter()
            .next()
            .ok_or(FolderEditError::NoEditableClips {
                group_id: GroupId(0),
            })?;
    let &ref_after = after
        .get(&reference_track_id)
        .ok_or(FolderEditError::TrackNotFound(reference_track_id))?;

    let mut pair_deltas_before = BTreeMap::new();
    let mut pair_deltas_after = BTreeMap::new();
    let mut max_drift_samples = 0u64;

    for (&track_id, &anchor_before) in before {
        let delta_before = anchor_before - ref_before;
        let anchor_after = match after.get(&track_id).copied() {
            Some(val) => val,
            None => anchor_before,
        };
        let delta_after = anchor_after - ref_after;
        let drift = (delta_after - delta_before).unsigned_abs() as u64;
        if drift > max_drift_samples {
            max_drift_samples = drift;
        }
        pair_deltas_before.insert(track_id, delta_before);
        pair_deltas_after.insert(track_id, delta_after);
    }

    Ok(PhaseDriftReport {
        max_drift_samples,
        reference_track_id,
        pair_deltas_before,
        pair_deltas_after,
        zero_drift: max_drift_samples == 0,
    })
}

fn find_drifted_track(report: &PhaseDriftReport) -> Option<TrackId> {
    for (&track_id, &before_delta) in &report.pair_deltas_before {
        let after_delta = report.pair_deltas_after.get(&track_id).copied()?;
        if after_delta != before_delta {
            return Some(track_id);
        }
    }
    None
}

#[cfg(test)]
mod tests;
