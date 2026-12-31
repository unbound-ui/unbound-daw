use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum VcaError {
    EmptyGroupName,
    DuplicateGroup { id: u32 },
    GroupNotFound { id: u32 },
    EmptyMemberName,
    DuplicateMember { track_id: u32 },
    MemberNotFound { track_id: u32 },
    NonFiniteGainDb { value: f64 },
    GainOutOfRange { value: f64, min: f64, max: f64 },
    InvalidRangeLimits { min: f64, max: f64 },
    CycleDetected { group_id: u32 },
    MaxNestingDepthExceeded { group_id: u32, limit: usize },
    SpillOrderConflict { group_id: u32, track_id: u32 },
}

impl fmt::Display for VcaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroupName => write!(f, "VCA 编组名称不能为空"),
            Self::DuplicateGroup { id } => write!(f, "VCA 编组编号重复: {id}"),
            Self::GroupNotFound { id } => write!(f, "未找到指定 VCA 编组: {id}"),
            Self::EmptyMemberName => write!(f, "编组成员音轨名称不能为空"),
            Self::DuplicateMember { track_id } => {
                write!(f, "成员音轨已在编组中存在: {track_id}")
            }
            Self::MemberNotFound { track_id } => {
                write!(f, "编组中未找到指定成员音轨: {track_id}")
            }
            Self::NonFiniteGainDb { value } => {
                write!(f, "增益分贝值必须为有限数值: {value}")
            }
            Self::GainOutOfRange { value, min, max } => {
                write!(f, "增益分贝值超出允许范围 [{min}, {max}]: {value}")
            }
            Self::InvalidRangeLimits { min, max } => {
                write!(
                    f,
                    "推子分贝上下限配置无效: 最小值 {min} 必须小于最大值 {max}"
                )
            }
            Self::CycleDetected { group_id } => {
                write!(f, "检测到 VCA 编组嵌套循环引用: {group_id}")
            }
            Self::MaxNestingDepthExceeded { group_id, limit } => {
                write!(f, "VCA 编组嵌套层级超过上限 {limit}: {group_id}")
            }
            Self::SpillOrderConflict { group_id, track_id } => {
                write!(
                    f,
                    "编组 {group_id} 中成员音轨 {track_id} 的展开排序索引冲突"
                )
            }
        }
    }
}

impl Error for VcaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaSpillMode {
    Collapsed,
    Spilled,
    SpilledPinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaAutomationMode {
    Off,
    Read,
    Touch,
    Latch,
    CoalescePreview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaMemberTrack {
    pub track_id: u32,
    pub name: String,
    pub local_fader_db: f64,
    pub local_muted: bool,
    pub local_soloed: bool,
    pub solo_safe: bool,
    pub spill_order: u32,
    pub automation_locked: bool,
}

impl VcaMemberTrack {
    pub fn new(track_id: u32, name: impl Into<String>, spill_order: u32) -> Self {
        Self {
            track_id,
            name: name.into(),
            local_fader_db: 0.0,
            local_muted: false,
            local_soloed: false,
            solo_safe: false,
            spill_order,
            automation_locked: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroup {
    pub id: u32,
    pub name: String,
    pub parent_group_id: Option<u32>,
    pub master_fader_db: f64,
    pub master_muted: bool,
    pub master_soloed: bool,
    pub spill_mode: VcaSpillMode,
    pub automation_mode: VcaAutomationMode,
    pub members: Vec<VcaMemberTrack>,
}

impl VcaGroup {
    pub fn new(id: u32, name: impl Into<String>, parent_group_id: Option<u32>) -> Self {
        Self {
            id,
            name: name.into(),
            parent_group_id,
            master_fader_db: 0.0,
            master_muted: false,
            master_soloed: false,
            spill_mode: VcaSpillMode::Collapsed,
            automation_mode: VcaAutomationMode::Read,
            members: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedMemberState {
    pub track_id: u32,
    pub name: String,
    pub group_id: u32,
    pub effective_fader_db: f64,
    pub effective_linear_gain: f64,
    pub effective_muted: bool,
    pub effective_soloed: bool,
    pub inherited_mute: bool,
    pub inherited_solo: bool,
    pub solo_suppressed_by_other: bool,
    pub master_offset_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillViewEntry {
    pub track_id: u32,
    pub name: String,
    pub source_group_id: u32,
    pub nesting_depth: usize,
    pub spill_order: u32,
    pub is_pinned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceResult {
    pub group_id: u32,
    pub applied_delta_db: f64,
    pub updated_member_ids: Vec<u32>,
    pub skipped_locked_ids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaSpillPlan {
    min_fader_db: f64,
    max_fader_db: f64,
    max_nesting_depth: usize,
    groups: BTreeMap<u32, VcaGroup>,
    active_spill_group_id: Option<u32>,
}

impl Default for VcaSpillPlan {
    fn default() -> Self {
        Self::new()
    }
}

impl VcaSpillPlan {
    pub fn new() -> Self {
        Self {
            min_fader_db: -96.0,
            max_fader_db: 12.0,
            max_nesting_depth: 8,
            groups: BTreeMap::new(),
            active_spill_group_id: None,
        }
    }

    pub fn with_limits(
        min_fader_db: f64,
        max_fader_db: f64,
        max_nesting_depth: usize,
    ) -> Result<Self, VcaError> {
        if !min_fader_db.is_finite() {
            return Err(VcaError::NonFiniteGainDb {
                value: min_fader_db,
            });
        }
        if !max_fader_db.is_finite() {
            return Err(VcaError::NonFiniteGainDb {
                value: max_fader_db,
            });
        }
        if min_fader_db >= max_fader_db {
            return Err(VcaError::InvalidRangeLimits {
                min: min_fader_db,
                max: max_fader_db,
            });
        }
        Ok(Self {
            min_fader_db,
            max_fader_db,
            max_nesting_depth,
            groups: BTreeMap::new(),
            active_spill_group_id: None,
        })
    }

    pub fn min_fader_db(&self) -> f64 {
        self.min_fader_db
    }

    pub fn max_fader_db(&self) -> f64 {
        self.max_fader_db
    }

    pub fn max_nesting_depth(&self) -> usize {
        self.max_nesting_depth
    }

    pub fn active_spill_group_id(&self) -> Option<u32> {
        self.active_spill_group_id
    }

    pub fn group(&self, group_id: u32) -> Option<&VcaGroup> {
        self.groups.get(&group_id)
    }

    pub fn group_count(&self) -> usize {
        self.groups.len()
    }

    fn validate_gain_db(&self, value: f64) -> Result<(), VcaError> {
        if !value.is_finite() {
            return Err(VcaError::NonFiniteGainDb { value });
        }
        if value < self.min_fader_db || value > self.max_fader_db {
            return Err(VcaError::GainOutOfRange {
                value,
                min: self.min_fader_db,
                max: self.max_fader_db,
            });
        }
        Ok(())
    }

    pub fn add_group(&mut self, group: VcaGroup) -> Result<(), VcaError> {
        if group.name.trim().is_empty() {
            return Err(VcaError::EmptyGroupName);
        }
        if self.groups.contains_key(&group.id) {
            return Err(VcaError::DuplicateGroup { id: group.id });
        }
        self.validate_gain_db(group.master_fader_db)?;
        let mut seen_tracks = BTreeSet::new();
        let mut seen_orders = BTreeSet::new();
        for member in &group.members {
            if member.name.trim().is_empty() {
                return Err(VcaError::EmptyMemberName);
            }
            if !seen_tracks.insert(member.track_id) {
                return Err(VcaError::DuplicateMember {
                    track_id: member.track_id,
                });
            }
            if !seen_orders.insert(member.spill_order) {
                return Err(VcaError::SpillOrderConflict {
                    group_id: group.id,
                    track_id: member.track_id,
                });
            }
            self.validate_gain_db(member.local_fader_db)?;
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn add_member(&mut self, group_id: u32, member: VcaMemberTrack) -> Result<(), VcaError> {
        if member.name.trim().is_empty() {
            return Err(VcaError::EmptyMemberName);
        }
        self.validate_gain_db(member.local_fader_db)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        if group
            .members
            .iter()
            .any(|existing| existing.track_id == member.track_id)
        {
            return Err(VcaError::DuplicateMember {
                track_id: member.track_id,
            });
        }
        if group
            .members
            .iter()
            .any(|existing| existing.spill_order == member.spill_order)
        {
            return Err(VcaError::SpillOrderConflict {
                group_id,
                track_id: member.track_id,
            });
        }
        group.members.push(member);
        Ok(())
    }

    pub fn set_master_fader_db(&mut self, group_id: u32, db: f64) -> Result<(), VcaError> {
        self.validate_gain_db(db)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        group.master_fader_db = db;
        Ok(())
    }

    pub fn set_master_mute(&mut self, group_id: u32, muted: bool) -> Result<(), VcaError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        group.master_muted = muted;
        Ok(())
    }

    pub fn set_master_solo(&mut self, group_id: u32, soloed: bool) -> Result<(), VcaError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        group.master_soloed = soloed;
        Ok(())
    }

    pub fn set_member_fader_db(
        &mut self,
        group_id: u32,
        track_id: u32,
        db: f64,
    ) -> Result<(), VcaError> {
        self.validate_gain_db(db)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        let member = group
            .members
            .iter_mut()
            .find(|item| item.track_id == track_id)
            .ok_or(VcaError::MemberNotFound { track_id })?;
        member.local_fader_db = db;
        Ok(())
    }

    pub fn set_member_mute(
        &mut self,
        group_id: u32,
        track_id: u32,
        muted: bool,
    ) -> Result<(), VcaError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        let member = group
            .members
            .iter_mut()
            .find(|item| item.track_id == track_id)
            .ok_or(VcaError::MemberNotFound { track_id })?;
        member.local_muted = muted;
        Ok(())
    }

    pub fn set_member_solo(
        &mut self,
        group_id: u32,
        track_id: u32,
        soloed: bool,
    ) -> Result<(), VcaError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        let member = group
            .members
            .iter_mut()
            .find(|item| item.track_id == track_id)
            .ok_or(VcaError::MemberNotFound { track_id })?;
        member.local_soloed = soloed;
        Ok(())
    }

    pub fn validate_hierarchy(&self) -> Result<(), VcaError> {
        for &group_id in self.groups.keys() {
            let _ = self.ancestor_chain(group_id)?;
        }
        Ok(())
    }

    fn ancestor_chain(&self, group_id: u32) -> Result<Vec<u32>, VcaError> {
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut current = Some(group_id);
        while let Some(id) = current {
            if !visited.insert(id) {
                return Err(VcaError::CycleDetected { group_id: id });
            }
            let group = self.groups.get(&id).ok_or(VcaError::GroupNotFound { id })?;
            if chain.len() >= self.max_nesting_depth {
                return Err(VcaError::MaxNestingDepthExceeded {
                    group_id: id,
                    limit: self.max_nesting_depth,
                });
            }
            chain.push(id);
            current = group.parent_group_id;
        }
        Ok(chain)
    }

    pub fn accumulate_master_offset_db(&self, group_id: u32) -> Result<f64, VcaError> {
        let chain = self.ancestor_chain(group_id)?;
        let mut total = 0.0;
        for id in chain {
            if let Some(group) = self.groups.get(&id) {
                total += group.master_fader_db;
            }
        }
        Ok(total)
    }

    pub fn db_to_linear_gain(db: f64, floor_db: f64) -> f64 {
        if !db.is_finite() || db <= floor_db {
            return 0.0;
        }
        10.0_f64.powf(db / 20.0)
    }

    pub fn resolve_all(&self) -> Result<Vec<ResolvedMemberState>, VcaError> {
        self.validate_hierarchy()?;
        let mut intermediates = Vec::new();
        let mut any_solo = false;

        for group in self.groups.values() {
            let chain = self.ancestor_chain(group.id)?;
            let mut offset_db = 0.0;
            let mut inherited_mute = false;
            let mut inherited_solo = false;

            for id in chain {
                if let Some(node) = self.groups.get(&id) {
                    offset_db += node.master_fader_db;
                    inherited_mute |= node.master_muted;
                    inherited_solo |= node.master_soloed;
                }
            }

            for member in &group.members {
                let raw_db = member.local_fader_db + offset_db;
                let effective_fader_db = raw_db.clamp(self.min_fader_db, self.max_fader_db);
                let effective_soloed = member.local_soloed || inherited_solo;
                if effective_soloed {
                    any_solo = true;
                }
                intermediates.push((
                    group.id,
                    member,
                    offset_db,
                    effective_fader_db,
                    inherited_mute,
                    inherited_solo,
                    effective_soloed,
                ));
            }
        }

        let mut resolved = Vec::with_capacity(intermediates.len());
        for (
            group_id,
            member,
            master_offset_db,
            effective_fader_db,
            inherited_mute,
            inherited_solo,
            effective_soloed,
        ) in intermediates
        {
            let solo_suppressed_by_other = any_solo && !effective_soloed && !member.solo_safe;
            let effective_muted = member.local_muted || inherited_mute || solo_suppressed_by_other;
            let effective_linear_gain = if effective_muted {
                0.0
            } else {
                Self::db_to_linear_gain(effective_fader_db, self.min_fader_db)
            };
            resolved.push(ResolvedMemberState {
                track_id: member.track_id,
                name: member.name.clone(),
                group_id,
                effective_fader_db,
                effective_linear_gain,
                effective_muted,
                effective_soloed,
                inherited_mute,
                inherited_solo,
                solo_suppressed_by_other,
                master_offset_db,
            });
        }

        resolved.sort_by_key(|item| (item.group_id, item.track_id));
        Ok(resolved)
    }

    pub fn build_spill_view(&self, group_id: u32) -> Result<Vec<SpillViewEntry>, VcaError> {
        self.validate_hierarchy()?;
        let root = self
            .groups
            .get(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        let is_pinned = root.spill_mode == VcaSpillMode::SpilledPinned;

        let mut entries = Vec::new();
        let mut queue = vec![(group_id, 0usize)];
        let mut visited = BTreeSet::new();

        while let Some((current_id, depth)) = queue.pop() {
            if !visited.insert(current_id) {
                continue;
            }
            if let Some(group) = self.groups.get(&current_id) {
                for member in &group.members {
                    entries.push(SpillViewEntry {
                        track_id: member.track_id,
                        name: member.name.clone(),
                        source_group_id: current_id,
                        nesting_depth: depth,
                        spill_order: member.spill_order,
                        is_pinned,
                    });
                }
                for child in self.groups.values() {
                    if child.parent_group_id == Some(current_id) {
                        queue.push((child.id, depth + 1));
                    }
                }
            }
        }

        entries.sort_by_key(|item| (item.nesting_depth, item.source_group_id, item.spill_order));
        Ok(entries)
    }

    pub fn toggle_spill(
        &mut self,
        group_id: u32,
        mode: VcaSpillMode,
    ) -> Result<Vec<SpillViewEntry>, VcaError> {
        self.validate_hierarchy()?;
        if !self.groups.contains_key(&group_id) {
            return Err(VcaError::GroupNotFound { id: group_id });
        }

        if mode == VcaSpillMode::Collapsed {
            if let Some(group) = self.groups.get_mut(&group_id) {
                group.spill_mode = VcaSpillMode::Collapsed;
            }
            if self.active_spill_group_id == Some(group_id) {
                self.active_spill_group_id = None;
            }
            return Ok(Vec::new());
        }

        if let Some(prev_id) = self.active_spill_group_id
            && prev_id != group_id
            && let Some(prev_group) = self.groups.get_mut(&prev_id)
            && prev_group.spill_mode != VcaSpillMode::SpilledPinned
        {
            prev_group.spill_mode = VcaSpillMode::Collapsed;
        }

        if let Some(group) = self.groups.get_mut(&group_id) {
            group.spill_mode = mode;
        }
        self.active_spill_group_id = Some(group_id);
        self.build_spill_view(group_id)
    }

    pub fn coalesce_master_to_members(
        &mut self,
        group_id: u32,
    ) -> Result<CoalesceResult, VcaError> {
        self.validate_hierarchy()?;
        let min_db = self.min_fader_db;
        let max_db = self.max_fader_db;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound { id: group_id })?;
        let applied_delta_db = group.master_fader_db;
        let mut updated_member_ids = Vec::new();
        let mut skipped_locked_ids = Vec::new();

        for member in &mut group.members {
            if member.automation_locked {
                skipped_locked_ids.push(member.track_id);
                continue;
            }
            member.local_fader_db =
                (member.local_fader_db + applied_delta_db).clamp(min_db, max_db);
            updated_member_ids.push(member.track_id);
        }

        group.master_fader_db = 0.0;
        Ok(CoalesceResult {
            group_id,
            applied_delta_db,
            updated_member_ids,
            skipped_locked_ids,
        })
    }
}

#[cfg(test)]
mod tests;
