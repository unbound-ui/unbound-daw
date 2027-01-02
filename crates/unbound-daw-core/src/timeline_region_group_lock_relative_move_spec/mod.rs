use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickPos(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickDelta(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnlockReason {
    PhaseAlign,
    FineTrim,
    SlipAdjust,
    ManualNudge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DissolveMode {
    FlattenOneLevel,
    ExplodeAll,
    PromoteChildrenOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GroupLockState {
    Locked,
    Unlocked,
    Frozen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupPolicy {
    pub max_nesting_depth: usize,
    pub allow_temp_unlock: bool,
    pub max_concurrent_unlocks_per_group: usize,
    pub auto_dissolve_below_min_members: bool,
    pub min_members_to_keep_group: usize,
    pub clamp_timeline_start_zero: bool,
    pub preserve_relative_offsets_on_boundary: bool,
}

impl Default for GroupPolicy {
    fn default() -> Self {
        Self {
            max_nesting_depth: 8,
            allow_temp_unlock: true,
            max_concurrent_unlocks_per_group: 4,
            auto_dissolve_below_min_members: true,
            min_members_to_keep_group: 2,
            clamp_timeline_start_zero: true,
            preserve_relative_offsets_on_boundary: true,
        }
    }
}

impl GroupPolicy {
    pub fn validate(&self) -> Result<(), GroupSpecError> {
        if self.max_nesting_depth == 0 {
            return Err(GroupSpecError::InvalidPolicy(
                "最大嵌套深度必须大于零".to_string(),
            ));
        }
        if self.min_members_to_keep_group == 0 {
            return Err(GroupSpecError::InvalidPolicy(
                "最小保留成员数必须大于零".to_string(),
            ));
        }
        if self.allow_temp_unlock && self.max_concurrent_unlocks_per_group == 0 {
            return Err(GroupSpecError::InvalidPolicy(
                "允许临时解锁时并发解锁上限必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipItem {
    pub id: ClipId,
    pub track_id: TrackId,
    pub start: TickPos,
    pub duration: u64,
    pub label: String,
    pub group_id: Option<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberOffset {
    pub clip_id: ClipId,
    pub offset_from_anchor: i64,
    pub track_id: TrackId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupUnlockLease {
    pub clip_id: ClipId,
    pub group_id: GroupId,
    pub reason: UnlockReason,
    pub original_offset_from_anchor: i64,
    pub original_start: i64,
    pub remaining_edits: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipGroup {
    pub id: GroupId,
    pub name: String,
    pub parent_id: Option<GroupId>,
    pub child_groups: BTreeSet<GroupId>,
    pub direct_clips: BTreeSet<ClipId>,
    pub anchor_clip_id: ClipId,
    pub anchor_start: i64,
    pub relative_offsets: BTreeMap<ClipId, MemberOffset>,
    pub lock_state: GroupLockState,
    pub depth: usize,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupMoveOutcome {
    pub group_id: GroupId,
    pub requested_delta: i64,
    pub applied_delta: i64,
    pub clamped_by_boundary: bool,
    pub moved_clips: BTreeSet<ClipId>,
    pub skipped_unlocked_clips: BTreeSet<ClipId>,
    pub affected_subgroups: BTreeSet<GroupId>,
    pub new_anchor_start: i64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupDissolveOutcome {
    pub dissolved_groups: BTreeSet<GroupId>,
    pub promoted_groups: BTreeMap<GroupId, Option<GroupId>>,
    pub released_clips: BTreeSet<ClipId>,
    pub revoked_unlock_leases: BTreeSet<ClipId>,
    pub preserved_parent_id: Option<GroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupAuditSnapshot {
    pub group_count: usize,
    pub clip_count: usize,
    pub active_unlock_count: usize,
    pub max_observed_depth: usize,
    pub max_offset_drift: i64,
    pub has_cycle: bool,
    pub orphan_clips: BTreeSet<ClipId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupSpecError {
    InvalidPolicy(String),
    EmptyGroupName,
    DuplicateClipId(ClipId),
    DuplicateGroupId(GroupId),
    ClipNotFound(ClipId),
    GroupNotFound(GroupId),
    ClipAlreadyGrouped(ClipId, GroupId),
    ClipNotInGroup(ClipId, GroupId),
    InvalidClipDuration(ClipId),
    NegativePosition(ClipId, i64),
    InsufficientMembers(usize, usize),
    NestingDepthExceeded(usize, usize),
    CycleDetected(GroupId),
    GroupFrozen(GroupId),
    TempUnlockDisabled,
    TempUnlockLimitReached(GroupId, usize),
    ClipAlreadyUnlocked(ClipId),
    ClipNotUnlocked(ClipId),
    LeaseExhausted(ClipId),
    ArithmeticOverflow(String),
    UnlockBlocksFreeze(GroupId, usize),
    GroupAlreadyHasParent(GroupId, GroupId),
    ZeroMaxEdits(ClipId),
}

impl fmt::Display for GroupSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "编组策略无效：{}", msg),
            Self::EmptyGroupName => write!(f, "编组名称不能为空"),
            Self::DuplicateClipId(id) => write!(f, "剪辑标识重复：{}", id.0),
            Self::DuplicateGroupId(id) => write!(f, "编组标识重复：{}", id.0),
            Self::ClipNotFound(id) => write!(f, "未找到剪辑：{}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到编组：{}", id.0),
            Self::ClipAlreadyGrouped(cid, gid) => {
                write!(f, "剪辑 {} 已属于编组 {}", cid.0, gid.0)
            }
            Self::ClipNotInGroup(cid, gid) => {
                write!(f, "剪辑 {} 不属于编组 {}", cid.0, gid.0)
            }
            Self::InvalidClipDuration(id) => write!(f, "剪辑 {} 时长必须大于零", id.0),
            Self::NegativePosition(id, pos) => {
                write!(f, "剪辑 {} 目标位置不能为负：{}", id.0, pos)
            }
            Self::InsufficientMembers(actual, required) => {
                write!(
                    f,
                    "编组成员数量不足：当前 {}，至少需要 {}",
                    actual, required
                )
            }
            Self::NestingDepthExceeded(depth, limit) => {
                write!(f, "嵌套深度 {} 超过上限 {}", depth, limit)
            }
            Self::CycleDetected(id) => write!(f, "检测到编组层级环路：{}", id.0),
            Self::GroupFrozen(id) => write!(f, "编组 {} 已冻结，禁止修改", id.0),
            Self::TempUnlockDisabled => write!(f, "当前策略禁止组内单剪辑临时解锁"),
            Self::TempUnlockLimitReached(id, limit) => {
                write!(f, "编组 {} 临时解锁数量已达上限 {}", id.0, limit)
            }
            Self::ClipAlreadyUnlocked(id) => write!(f, "剪辑 {} 已处于临时解锁状态", id.0),
            Self::ClipNotUnlocked(id) => write!(f, "剪辑 {} 未处于临时解锁状态", id.0),
            Self::LeaseExhausted(id) => write!(f, "剪辑 {} 临时解锁可编辑次数已耗尽", id.0),
            Self::ArithmeticOverflow(msg) => write!(f, "时间线算术溢出：{}", msg),
            Self::UnlockBlocksFreeze(id, count) => {
                write!(f, "编组 {} 仍有 {} 个临时解锁剪辑，禁止冻结", id.0, count)
            }
            Self::GroupAlreadyHasParent(child, parent) => {
                write!(f, "编组 {} 已挂接在父编组 {} 下", child.0, parent.0)
            }
            Self::ZeroMaxEdits(id) => write!(f, "剪辑 {} 临时解锁最大编辑次数必须大于零", id.0),
        }
    }
}

impl std::error::Error for GroupSpecError {}

#[derive(Debug, Clone)]
pub struct TimelineGroupManager {
    policy: GroupPolicy,
    clips: BTreeMap<ClipId, ClipItem>,
    groups: BTreeMap<GroupId, ClipGroup>,
    unlock_leases: BTreeMap<ClipId, GroupUnlockLease>,
    next_revision: u64,
}

impl TimelineGroupManager {
    pub fn new(policy: GroupPolicy) -> Result<Self, GroupSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            clips: BTreeMap::new(),
            groups: BTreeMap::new(),
            unlock_leases: BTreeMap::new(),
            next_revision: 1,
        })
    }

    pub fn with_default_policy() -> Self {
        Self {
            policy: GroupPolicy::default(),
            clips: BTreeMap::new(),
            groups: BTreeMap::new(),
            unlock_leases: BTreeMap::new(),
            next_revision: 1,
        }
    }

    pub fn policy(&self) -> &GroupPolicy {
        &self.policy
    }

    pub fn clip(&self, id: ClipId) -> Option<&ClipItem> {
        self.clips.get(&id)
    }

    pub fn group(&self, id: GroupId) -> Option<&ClipGroup> {
        self.groups.get(&id)
    }

    pub fn unlock_lease(&self, clip_id: ClipId) -> Option<&GroupUnlockLease> {
        self.unlock_leases.get(&clip_id)
    }

    pub fn add_clip(&mut self, clip: ClipItem) -> Result<(), GroupSpecError> {
        if self.clips.contains_key(&clip.id) {
            return Err(GroupSpecError::DuplicateClipId(clip.id));
        }
        if clip.duration == 0 {
            return Err(GroupSpecError::InvalidClipDuration(clip.id));
        }
        if clip.start.0 < 0 {
            return Err(GroupSpecError::NegativePosition(clip.id, clip.start.0));
        }
        if let Some(existing_group) = clip.group_id {
            return Err(GroupSpecError::ClipAlreadyGrouped(clip.id, existing_group));
        }
        self.clips.insert(clip.id, clip);
        Ok(())
    }

    fn take_revision(&mut self) -> Result<u64, GroupSpecError> {
        let rev = self.next_revision;
        self.next_revision = self
            .next_revision
            .checked_add(1)
            .ok_or_else(|| GroupSpecError::ArithmeticOverflow("修订号溢出".to_string()))?;
        Ok(rev)
    }

    fn build_offsets(
        &self,
        clip_ids: &BTreeSet<ClipId>,
    ) -> Result<(ClipId, i64, BTreeMap<ClipId, MemberOffset>), GroupSpecError> {
        let mut anchor: Option<(ClipId, i64)> = None;
        for cid in clip_ids {
            let clip = self
                .clips
                .get(cid)
                .ok_or(GroupSpecError::ClipNotFound(*cid))?;
            match anchor {
                None => anchor = Some((*cid, clip.start.0)),
                Some((aid, astart)) => {
                    if clip.start.0 < astart || (clip.start.0 == astart && cid.0 < aid.0) {
                        anchor = Some((*cid, clip.start.0));
                    }
                }
            }
        }
        let (anchor_clip_id, anchor_start) = anchor.ok_or(GroupSpecError::InsufficientMembers(
            0,
            self.policy.min_members_to_keep_group,
        ))?;
        let mut offsets = BTreeMap::new();
        for cid in clip_ids {
            let clip = self
                .clips
                .get(cid)
                .ok_or(GroupSpecError::ClipNotFound(*cid))?;
            let diff = clip.start.0.checked_sub(anchor_start).ok_or_else(|| {
                GroupSpecError::ArithmeticOverflow("计算相对偏移溢出".to_string())
            })?;
            offsets.insert(
                *cid,
                MemberOffset {
                    clip_id: *cid,
                    offset_from_anchor: diff,
                    track_id: clip.track_id,
                },
            );
        }
        Ok((anchor_clip_id, anchor_start, offsets))
    }

    pub fn create_group(
        &mut self,
        id: GroupId,
        name: String,
        member_clips: BTreeSet<ClipId>,
    ) -> Result<GroupId, GroupSpecError> {
        if name.trim().is_empty() {
            return Err(GroupSpecError::EmptyGroupName);
        }
        if self.groups.contains_key(&id) {
            return Err(GroupSpecError::DuplicateGroupId(id));
        }
        if member_clips.len() < self.policy.min_members_to_keep_group {
            return Err(GroupSpecError::InsufficientMembers(
                member_clips.len(),
                self.policy.min_members_to_keep_group,
            ));
        }
        for cid in &member_clips {
            let clip = self
                .clips
                .get(cid)
                .ok_or(GroupSpecError::ClipNotFound(*cid))?;
            if let Some(gid) = clip.group_id {
                return Err(GroupSpecError::ClipAlreadyGrouped(*cid, gid));
            }
        }
        let (anchor_clip_id, anchor_start, relative_offsets) = self.build_offsets(&member_clips)?;
        let revision = self.take_revision()?;
        for cid in &member_clips {
            if let Some(clip) = self.clips.get_mut(cid) {
                clip.group_id = Some(id);
            }
        }
        let group = ClipGroup {
            id,
            name,
            parent_id: None,
            child_groups: BTreeSet::new(),
            direct_clips: member_clips,
            anchor_clip_id,
            anchor_start,
            relative_offsets,
            lock_state: GroupLockState::Locked,
            depth: 1,
            revision,
        };
        self.groups.insert(id, group);
        Ok(id)
    }

    fn collect_subtree_groups(&self, root: GroupId) -> Result<BTreeSet<GroupId>, GroupSpecError> {
        let mut visited = BTreeSet::new();
        let mut stack = vec![root];
        while let Some(gid) = stack.pop() {
            if !visited.insert(gid) {
                return Err(GroupSpecError::CycleDetected(gid));
            }
            let group = self
                .groups
                .get(&gid)
                .ok_or(GroupSpecError::GroupNotFound(gid))?;
            for child in &group.child_groups {
                stack.push(*child);
            }
        }
        Ok(visited)
    }

    fn subtree_height(
        &self,
        root: GroupId,
        visiting: &mut BTreeSet<GroupId>,
    ) -> Result<usize, GroupSpecError> {
        if !visiting.insert(root) {
            return Err(GroupSpecError::CycleDetected(root));
        }
        let children = self
            .groups
            .get(&root)
            .ok_or(GroupSpecError::GroupNotFound(root))?
            .child_groups
            .clone();
        let mut max_child_height = 0usize;
        for child in children {
            let h = self.subtree_height(child, visiting)?;
            if h > max_child_height {
                max_child_height = h;
            }
        }
        visiting.remove(&root);
        max_child_height
            .checked_add(1)
            .ok_or_else(|| GroupSpecError::ArithmeticOverflow("嵌套高度计算溢出".to_string()))
    }

    fn recompute_depths(&mut self, root: GroupId, root_depth: usize) -> Result<(), GroupSpecError> {
        let mut stack = vec![(root, root_depth)];
        let mut seen = BTreeSet::new();
        while let Some((gid, d)) = stack.pop() {
            if !seen.insert(gid) {
                return Err(GroupSpecError::CycleDetected(gid));
            }
            let group = self
                .groups
                .get_mut(&gid)
                .ok_or(GroupSpecError::GroupNotFound(gid))?;
            group.depth = d;
            let next_d = d
                .checked_add(1)
                .ok_or_else(|| GroupSpecError::ArithmeticOverflow("深度递增溢出".to_string()))?;
            let children: Vec<GroupId> = group.child_groups.iter().copied().collect();
            for child in children {
                stack.push((child, next_d));
            }
        }
        Ok(())
    }

    pub fn nest_group(
        &mut self,
        child_id: GroupId,
        parent_id: GroupId,
    ) -> Result<usize, GroupSpecError> {
        if child_id == parent_id {
            return Err(GroupSpecError::CycleDetected(child_id));
        }
        let parent_depth = {
            let parent = self
                .groups
                .get(&parent_id)
                .ok_or(GroupSpecError::GroupNotFound(parent_id))?;
            if parent.lock_state == GroupLockState::Frozen {
                return Err(GroupSpecError::GroupFrozen(parent_id));
            }
            parent.depth
        };
        {
            let child = self
                .groups
                .get(&child_id)
                .ok_or(GroupSpecError::GroupNotFound(child_id))?;
            if child.lock_state == GroupLockState::Frozen {
                return Err(GroupSpecError::GroupFrozen(child_id));
            }
            if let Some(existing_parent) = child.parent_id {
                return Err(GroupSpecError::GroupAlreadyHasParent(
                    child_id,
                    existing_parent,
                ));
            }
        }
        let child_subtree = self.collect_subtree_groups(child_id)?;
        if child_subtree.contains(&parent_id) {
            return Err(GroupSpecError::CycleDetected(parent_id));
        }
        let mut visiting = BTreeSet::new();
        let child_height = self.subtree_height(child_id, &mut visiting)?;
        let resulting_max_depth = parent_depth
            .checked_add(child_height)
            .ok_or_else(|| GroupSpecError::ArithmeticOverflow("嵌套深度溢出".to_string()))?;
        if resulting_max_depth > self.policy.max_nesting_depth {
            return Err(GroupSpecError::NestingDepthExceeded(
                resulting_max_depth,
                self.policy.max_nesting_depth,
            ));
        }
        let new_child_depth = parent_depth
            .checked_add(1)
            .ok_or_else(|| GroupSpecError::ArithmeticOverflow("子组深度溢出".to_string()))?;
        if let Some(parent) = self.groups.get_mut(&parent_id) {
            parent.child_groups.insert(child_id);
        }
        if let Some(child) = self.groups.get_mut(&child_id) {
            child.parent_id = Some(parent_id);
        }
        self.recompute_depths(child_id, new_child_depth)?;
        let rev = self.take_revision()?;
        if let Some(parent) = self.groups.get_mut(&parent_id) {
            parent.revision = rev;
        }
        Ok(new_child_depth)
    }

    fn count_active_unlocks_in_subtree(&self, root: GroupId) -> Result<usize, GroupSpecError> {
        let subtree = self.collect_subtree_groups(root)?;
        let mut count = 0usize;
        for lease in self.unlock_leases.values() {
            if subtree.contains(&lease.group_id) {
                count = count.checked_add(1).ok_or_else(|| {
                    GroupSpecError::ArithmeticOverflow("解锁计数溢出".to_string())
                })?;
            }
        }
        Ok(count)
    }

    pub fn set_lock_state(
        &mut self,
        group_id: GroupId,
        target: GroupLockState,
    ) -> Result<(), GroupSpecError> {
        if !self.groups.contains_key(&group_id) {
            return Err(GroupSpecError::GroupNotFound(group_id));
        }
        if target == GroupLockState::Frozen {
            let active_unlocks = self.count_active_unlocks_in_subtree(group_id)?;
            if active_unlocks > 0 {
                return Err(GroupSpecError::UnlockBlocksFreeze(group_id, active_unlocks));
            }
        }
        let rev = self.take_revision()?;
        if let Some(group) = self.groups.get_mut(&group_id) {
            group.lock_state = target;
            group.revision = rev;
        }
        Ok(())
    }

    pub fn temporarily_unlock_clip(
        &mut self,
        group_id: GroupId,
        clip_id: ClipId,
        reason: UnlockReason,
        max_edits: u32,
    ) -> Result<GroupUnlockLease, GroupSpecError> {
        if !self.policy.allow_temp_unlock {
            return Err(GroupSpecError::TempUnlockDisabled);
        }
        if max_edits == 0 {
            return Err(GroupSpecError::ZeroMaxEdits(clip_id));
        }
        let group = self
            .groups
            .get(&group_id)
            .ok_or(GroupSpecError::GroupNotFound(group_id))?;
        if group.lock_state == GroupLockState::Frozen {
            return Err(GroupSpecError::GroupFrozen(group_id));
        }
        if !group.direct_clips.contains(&clip_id) {
            return Err(GroupSpecError::ClipNotInGroup(clip_id, group_id));
        }
        if self.unlock_leases.contains_key(&clip_id) {
            return Err(GroupSpecError::ClipAlreadyUnlocked(clip_id));
        }
        let current_group_unlocks = self
            .unlock_leases
            .values()
            .filter(|l| l.group_id == group_id)
            .count();
        if current_group_unlocks >= self.policy.max_concurrent_unlocks_per_group {
            return Err(GroupSpecError::TempUnlockLimitReached(
                group_id,
                self.policy.max_concurrent_unlocks_per_group,
            ));
        }
        let offset = group
            .relative_offsets
            .get(&clip_id)
            .ok_or(GroupSpecError::ClipNotInGroup(clip_id, group_id))?
            .offset_from_anchor;
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(GroupSpecError::ClipNotFound(clip_id))?;
        let lease = GroupUnlockLease {
            clip_id,
            group_id,
            reason,
            original_offset_from_anchor: offset,
            original_start: clip.start.0,
            remaining_edits: max_edits,
        };
        self.unlock_leases.insert(clip_id, lease.clone());
        Ok(lease)
    }

    pub fn move_unlocked_clip(
        &mut self,
        clip_id: ClipId,
        delta: i64,
    ) -> Result<i64, GroupSpecError> {
        let group_id = self
            .unlock_leases
            .get(&clip_id)
            .ok_or(GroupSpecError::ClipNotUnlocked(clip_id))?
            .group_id;
        let remaining = self
            .unlock_leases
            .get(&clip_id)
            .ok_or(GroupSpecError::ClipNotUnlocked(clip_id))?
            .remaining_edits;
        if remaining == 0 {
            return Err(GroupSpecError::LeaseExhausted(clip_id));
        }
        if let Some(group) = self.groups.get(&group_id)
            && group.lock_state == GroupLockState::Frozen
        {
            return Err(GroupSpecError::GroupFrozen(group_id));
        }
        let current_start = self
            .clips
            .get(&clip_id)
            .ok_or(GroupSpecError::ClipNotFound(clip_id))?
            .start
            .0;
        let target_start = current_start
            .checked_add(delta)
            .ok_or_else(|| GroupSpecError::ArithmeticOverflow("单剪辑移动位置溢出".to_string()))?;
        if target_start < 0 {
            return Err(GroupSpecError::NegativePosition(clip_id, target_start));
        }
        if let Some(clip) = self.clips.get_mut(&clip_id) {
            clip.start = TickPos(target_start);
        }
        if let Some(lease) = self.unlock_leases.get_mut(&clip_id) {
            lease.remaining_edits -= 1;
        }
        Ok(target_start)
    }

    pub fn relock_clip(
        &mut self,
        clip_id: ClipId,
        preserve_new_offset: bool,
    ) -> Result<i64, GroupSpecError> {
        let lease = self
            .unlock_leases
            .remove(&clip_id)
            .ok_or(GroupSpecError::ClipNotUnlocked(clip_id))?;
        let anchor_start = self
            .groups
            .get(&lease.group_id)
            .ok_or(GroupSpecError::GroupNotFound(lease.group_id))?
            .anchor_start;
        let final_offset = if preserve_new_offset {
            let current_start = self
                .clips
                .get(&clip_id)
                .ok_or(GroupSpecError::ClipNotFound(clip_id))?
                .start
                .0;
            let new_offset = current_start.checked_sub(anchor_start).ok_or_else(|| {
                GroupSpecError::ArithmeticOverflow("重锁更新相对偏移溢出".to_string())
            })?;
            if let Some(group) = self.groups.get_mut(&lease.group_id)
                && let Some(entry) = group.relative_offsets.get_mut(&clip_id)
            {
                entry.offset_from_anchor = new_offset;
            }
            new_offset
        } else {
            let restored_start = anchor_start
                .checked_add(lease.original_offset_from_anchor)
                .ok_or_else(|| {
                    GroupSpecError::ArithmeticOverflow("重锁恢复位置溢出".to_string())
                })?;
            if restored_start < 0 {
                return Err(GroupSpecError::NegativePosition(clip_id, restored_start));
            }
            if let Some(clip) = self.clips.get_mut(&clip_id) {
                clip.start = TickPos(restored_start);
            }
            lease.original_offset_from_anchor
        };
        let rev = self.take_revision()?;
        if let Some(group) = self.groups.get_mut(&lease.group_id) {
            group.revision = rev;
        }
        Ok(final_offset)
    }

    pub fn move_group_relative(
        &mut self,
        group_id: GroupId,
        delta: i64,
    ) -> Result<GroupMoveOutcome, GroupSpecError> {
        let subtree = self.collect_subtree_groups(group_id)?;
        for gid in &subtree {
            let group = self
                .groups
                .get(gid)
                .ok_or(GroupSpecError::GroupNotFound(*gid))?;
            if group.lock_state == GroupLockState::Frozen {
                return Err(GroupSpecError::GroupFrozen(*gid));
            }
        }
        let mut moving_clips = BTreeSet::new();
        let mut skipped_unlocked_clips = BTreeSet::new();
        let mut min_start: Option<i64> = None;
        for gid in &subtree {
            let group = self
                .groups
                .get(gid)
                .ok_or(GroupSpecError::GroupNotFound(*gid))?;
            for cid in &group.direct_clips {
                if self.unlock_leases.contains_key(cid) {
                    skipped_unlocked_clips.insert(*cid);
                } else {
                    let clip = self
                        .clips
                        .get(cid)
                        .ok_or(GroupSpecError::ClipNotFound(*cid))?;
                    moving_clips.insert(*cid);
                    min_start = Some(match min_start {
                        None => clip.start.0,
                        Some(m) => m.min(clip.start.0),
                    });
                }
            }
        }
        let mut applied_delta = delta;
        let mut clamped_by_boundary = false;
        if let Some(m) = min_start {
            let proposed = m.checked_add(delta).ok_or_else(|| {
                GroupSpecError::ArithmeticOverflow("编组移动位置溢出".to_string())
            })?;
            if proposed < 0 {
                if self.policy.clamp_timeline_start_zero
                    && self.policy.preserve_relative_offsets_on_boundary
                {
                    applied_delta = 0i64.checked_sub(m).ok_or_else(|| {
                        GroupSpecError::ArithmeticOverflow("边界夹紧偏移计算溢出".to_string())
                    })?;
                    clamped_by_boundary = true;
                } else if !self.policy.clamp_timeline_start_zero {
                    return Err(GroupSpecError::NegativePosition(
                        *moving_clips
                            .iter()
                            .next()
                            .ok_or(GroupSpecError::GroupNotFound(group_id))?,
                        proposed,
                    ));
                }
            }
        }
        for cid in &moving_clips {
            let clip = self
                .clips
                .get_mut(cid)
                .ok_or(GroupSpecError::ClipNotFound(*cid))?;
            let next_start = clip.start.0.checked_add(applied_delta).ok_or_else(|| {
                GroupSpecError::ArithmeticOverflow("更新剪辑起点溢出".to_string())
            })?;
            if next_start < 0 {
                return Err(GroupSpecError::NegativePosition(*cid, next_start));
            }
            clip.start = TickPos(next_start);
        }
        let rev = self.take_revision()?;
        let mut new_anchor_start = 0i64;
        for gid in &subtree {
            let group = self
                .groups
                .get_mut(gid)
                .ok_or(GroupSpecError::GroupNotFound(*gid))?;
            group.anchor_start =
                group
                    .anchor_start
                    .checked_add(applied_delta)
                    .ok_or_else(|| {
                        GroupSpecError::ArithmeticOverflow("更新锚点位置溢出".to_string())
                    })?;
            group.revision = rev;
            if *gid == group_id {
                new_anchor_start = group.anchor_start;
            }
        }
        let mut affected_subgroups = subtree;
        affected_subgroups.remove(&group_id);
        Ok(GroupMoveOutcome {
            group_id,
            requested_delta: delta,
            applied_delta,
            clamped_by_boundary,
            moved_clips: moving_clips,
            skipped_unlocked_clips,
            affected_subgroups,
            new_anchor_start,
            revision: rev,
        })
    }

    pub fn dissolve_group(
        &mut self,
        group_id: GroupId,
        mode: DissolveMode,
    ) -> Result<GroupDissolveOutcome, GroupSpecError> {
        let (parent_id, direct_clips, child_groups, lock_state) = {
            let group = self
                .groups
                .get(&group_id)
                .ok_or(GroupSpecError::GroupNotFound(group_id))?;
            (
                group.parent_id,
                group.direct_clips.clone(),
                group.child_groups.clone(),
                group.lock_state,
            )
        };
        if lock_state == GroupLockState::Frozen {
            return Err(GroupSpecError::GroupFrozen(group_id));
        }

        let mut dissolved_groups = BTreeSet::new();
        let mut promoted_groups = BTreeMap::new();
        let mut released_clips = BTreeSet::new();
        let mut revoked_unlock_leases = BTreeSet::new();

        match mode {
            DissolveMode::FlattenOneLevel => {
                if let Some(pid) = parent_id
                    && let Some(parent) = self.groups.get_mut(&pid)
                {
                    parent.child_groups.remove(&group_id);
                    for child_id in &child_groups {
                        parent.child_groups.insert(*child_id);
                    }
                    for cid in &direct_clips {
                        parent.direct_clips.insert(*cid);
                    }
                }
                let target_depth = match parent_id {
                    Some(pid) => self
                        .groups
                        .get(&pid)
                        .ok_or(GroupSpecError::GroupNotFound(pid))?
                        .depth
                        .checked_add(1)
                        .ok_or_else(|| {
                            GroupSpecError::ArithmeticOverflow("提升子组深度溢出".to_string())
                        })?,
                    None => 1,
                };
                for child_id in &child_groups {
                    if let Some(child) = self.groups.get_mut(child_id) {
                        child.parent_id = parent_id;
                    }
                    self.recompute_depths(*child_id, target_depth)?;
                    promoted_groups.insert(*child_id, parent_id);
                }
                for cid in &direct_clips {
                    if let Some(clip) = self.clips.get_mut(cid) {
                        clip.group_id = parent_id;
                    }
                    if self.unlock_leases.remove(cid).is_some() {
                        revoked_unlock_leases.insert(*cid);
                    }
                    released_clips.insert(*cid);
                }
                if let Some(pid) = parent_id
                    && let Some(parent) = self.groups.get_mut(&pid)
                {
                    let anchor = parent.anchor_start;
                    for cid in &direct_clips {
                        if let Some(clip) = self.clips.get(cid) {
                            let off = clip.start.0.checked_sub(anchor).ok_or_else(|| {
                                GroupSpecError::ArithmeticOverflow("父组接管偏移溢出".to_string())
                            })?;
                            parent.relative_offsets.insert(
                                *cid,
                                MemberOffset {
                                    clip_id: *cid,
                                    offset_from_anchor: off,
                                    track_id: clip.track_id,
                                },
                            );
                        }
                    }
                }
                self.groups.remove(&group_id);
                dissolved_groups.insert(group_id);
            }
            DissolveMode::ExplodeAll => {
                let subtree = self.collect_subtree_groups(group_id)?;
                for gid in &subtree {
                    let g = self
                        .groups
                        .get(gid)
                        .ok_or(GroupSpecError::GroupNotFound(*gid))?;
                    if g.lock_state == GroupLockState::Frozen {
                        return Err(GroupSpecError::GroupFrozen(*gid));
                    }
                }
                if let Some(pid) = parent_id
                    && let Some(parent) = self.groups.get_mut(&pid)
                {
                    parent.child_groups.remove(&group_id);
                }
                for gid in &subtree {
                    if let Some(g) = self.groups.remove(gid) {
                        for cid in g.direct_clips {
                            if let Some(clip) = self.clips.get_mut(&cid) {
                                clip.group_id = None;
                            }
                            if self.unlock_leases.remove(&cid).is_some() {
                                revoked_unlock_leases.insert(cid);
                            }
                            released_clips.insert(cid);
                        }
                        dissolved_groups.insert(*gid);
                    }
                }
            }
            DissolveMode::PromoteChildrenOnly => {
                let target_depth = match parent_id {
                    Some(pid) => self
                        .groups
                        .get(&pid)
                        .ok_or(GroupSpecError::GroupNotFound(pid))?
                        .depth
                        .checked_add(1)
                        .ok_or_else(|| {
                            GroupSpecError::ArithmeticOverflow("提升子组深度溢出".to_string())
                        })?,
                    None => 1,
                };
                if let Some(pid) = parent_id
                    && let Some(parent) = self.groups.get_mut(&pid)
                {
                    for child_id in &child_groups {
                        parent.child_groups.insert(*child_id);
                    }
                }
                for child_id in &child_groups {
                    if let Some(child) = self.groups.get_mut(child_id) {
                        child.parent_id = parent_id;
                    }
                    self.recompute_depths(*child_id, target_depth)?;
                    promoted_groups.insert(*child_id, parent_id);
                }
                if let Some(group) = self.groups.get_mut(&group_id) {
                    group.child_groups.clear();
                }
                let below_min = direct_clips.len() < self.policy.min_members_to_keep_group;
                if below_min && self.policy.auto_dissolve_below_min_members {
                    if let Some(pid) = parent_id
                        && let Some(parent) = self.groups.get_mut(&pid)
                    {
                        parent.child_groups.remove(&group_id);
                    }
                    for cid in &direct_clips {
                        if let Some(clip) = self.clips.get_mut(cid) {
                            clip.group_id = None;
                        }
                        if self.unlock_leases.remove(cid).is_some() {
                            revoked_unlock_leases.insert(*cid);
                        }
                        released_clips.insert(*cid);
                    }
                    self.groups.remove(&group_id);
                    dissolved_groups.insert(group_id);
                }
            }
        }

        let _ = self.take_revision()?;
        Ok(GroupDissolveOutcome {
            dissolved_groups,
            promoted_groups,
            released_clips,
            revoked_unlock_leases,
            preserved_parent_id: parent_id,
        })
    }

    pub fn verify_relative_offsets(&self, group_id: GroupId) -> Result<i64, GroupSpecError> {
        let group = self
            .groups
            .get(&group_id)
            .ok_or(GroupSpecError::GroupNotFound(group_id))?;
        let mut max_drift = 0i64;
        for cid in &group.direct_clips {
            if self.unlock_leases.contains_key(cid) {
                continue;
            }
            let clip = self
                .clips
                .get(cid)
                .ok_or(GroupSpecError::ClipNotFound(*cid))?;
            let expected = group
                .relative_offsets
                .get(cid)
                .ok_or(GroupSpecError::ClipNotInGroup(*cid, group_id))?
                .offset_from_anchor;
            let actual = clip
                .start
                .0
                .checked_sub(group.anchor_start)
                .ok_or_else(|| {
                    GroupSpecError::ArithmeticOverflow("校验相对偏移差值溢出".to_string())
                })?;
            let drift = actual
                .checked_sub(expected)
                .ok_or_else(|| GroupSpecError::ArithmeticOverflow("计算偏移漂移溢出".to_string()))?
                .abs();
            if drift > max_drift {
                max_drift = drift;
            }
        }
        Ok(max_drift)
    }

    pub fn audit_snapshot(&self) -> GroupAuditSnapshot {
        let mut max_observed_depth = 0usize;
        let mut max_offset_drift = 0i64;
        let mut has_cycle = false;
        let mut orphan_clips = BTreeSet::new();

        for (gid, group) in &self.groups {
            if group.depth > max_observed_depth {
                max_observed_depth = group.depth;
            }
            if self.collect_subtree_groups(*gid).is_err() {
                has_cycle = true;
            }
            if let Ok(drift) = self.verify_relative_offsets(*gid)
                && drift > max_offset_drift
            {
                max_offset_drift = drift;
            }
        }
        for (cid, clip) in &self.clips {
            if let Some(gid) = clip.group_id
                && !self.groups.contains_key(&gid)
            {
                orphan_clips.insert(*cid);
            }
        }

        GroupAuditSnapshot {
            group_count: self.groups.len(),
            clip_count: self.clips.len(),
            active_unlock_count: self.unlock_leases.len(),
            max_observed_depth,
            max_offset_drift,
            has_cycle,
            orphan_clips,
        }
    }
}

#[cfg(test)]
mod tests;
