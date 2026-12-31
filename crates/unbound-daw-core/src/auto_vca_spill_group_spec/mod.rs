use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const MIN_GAIN_DB: f64 = -144.0;
pub const MAX_GAIN_DB: f64 = 24.0;
pub const SILENCE_FLOOR_DB: f64 = -144.0;
pub const UNITY_GAIN_DB: f64 = 0.0;
pub const MAX_VCA_NESTING_DEPTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaSpecError {
    DuplicateGroupId,
    DuplicateChannelId,
    GroupNotFound,
    ChannelNotFound,
    ParentGroupNotFound,
    EmptyGroupName,
    EmptyChannelName,
    SelfParentingNotAllowed,
    CycleDetected,
    MaxNestingDepthExceeded,
    GroupHasNestedChildren,
    NonFiniteGainValue,
    NonFiniteAutomationValue,
    InvalidTickRange,
    DuplicateAutomationTick,
    PreviewNotFound,
    PreviewRevisionMismatch,
    RollbackSnapshotNotFound,
    RollbackRevisionMismatch,
    ChannelAlreadyDecoupled,
    ChannelAlreadyCoupled,
}

impl VcaSpecError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::DuplicateGroupId => "编组标识已存在，禁止重复注册",
            Self::DuplicateChannelId => "通道标识已存在，禁止重复注册",
            Self::GroupNotFound => "未找到指定的编组",
            Self::ChannelNotFound => "未找到指定的通道",
            Self::ParentGroupNotFound => "未找到指定的上级编组",
            Self::EmptyGroupName => "编组名称不能为空",
            Self::EmptyChannelName => "通道名称不能为空",
            Self::SelfParentingNotAllowed => "编组不能将自身设为上级编组",
            Self::CycleDetected => "检测到多层编组嵌套循环引用",
            Self::MaxNestingDepthExceeded => "编组嵌套层级超过最大允许深度",
            Self::GroupHasNestedChildren => "编组仍包含下级子编组，无法直接删除",
            Self::NonFiniteGainValue => "增益值必须为有限数值",
            Self::NonFiniteAutomationValue => "自动化曲线节点值必须为有限数值",
            Self::InvalidTickRange => "自动化合并时间区间起始刻度不能大于结束刻度",
            Self::DuplicateAutomationTick => "自动化曲线中存在重复刻度节点",
            Self::PreviewNotFound => "未找到对应的自动化合并预览记录",
            Self::PreviewRevisionMismatch => "自动化合并预览版本已过期，请重新预览",
            Self::RollbackSnapshotNotFound => "未找到对应的回滚快照记录",
            Self::RollbackRevisionMismatch => "当前版本与回滚快照不匹配，禁止越级回滚",
            Self::ChannelAlreadyDecoupled => "通道已处于编组解耦状态",
            Self::ChannelAlreadyCoupled => "通道已处于编组联动状态",
        }
    }
}

impl fmt::Display for VcaSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl Error for VcaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GainMode {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillMode {
    Exclusive,
    Additive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillState {
    Collapsed,
    Expanded { include_nested: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillEntry {
    VcaMaster {
        group_id: VcaGroupId,
        depth: usize,
    },
    MemberChannel {
        channel_id: ChannelId,
        owner_group: VcaGroupId,
        depth: usize,
        decoupled: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoalesceScope {
    EntireTimeline,
    TickRange { start_tick: u64, end_tick: u64 },
}

impl CoalesceScope {
    pub fn validate(self) -> Result<(), VcaSpecError> {
        match self {
            Self::EntireTimeline => Ok(()),
            Self::TickRange {
                start_tick,
                end_tick,
            } => {
                if start_tick > end_tick {
                    Err(VcaSpecError::InvalidTickRange)
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn contains(self, tick: u64) -> bool {
        match self {
            Self::EntireTimeline => true,
            Self::TickRange {
                start_tick,
                end_tick,
            } => tick >= start_tick && tick <= end_tick,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroup {
    pub id: VcaGroupId,
    pub name: String,
    pub parent: Option<VcaGroupId>,
    pub gain_db: f64,
    pub mute: bool,
    pub solo: bool,
    pub spill: SpillState,
    pub members: BTreeSet<ChannelId>,
    pub automation: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStrip {
    pub id: ChannelId,
    pub name: String,
    pub base_fader_db: f64,
    pub mute: bool,
    pub solo: bool,
    pub solo_safe: bool,
    pub decoupled: bool,
    pub assigned_group: Option<VcaGroupId>,
    pub automation: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveChannelState {
    pub channel_id: ChannelId,
    pub base_fader_db: f64,
    pub vca_offset_db: f64,
    pub raw_gain_db: f64,
    pub effective_gain_db: f64,
    pub gain_clamped: bool,
    pub linear_amplitude: f64,
    pub effective_mute: bool,
    pub effective_solo: bool,
    pub muted_by_solo_in_place: bool,
    pub audible: bool,
    pub decoupled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceChannelDiff {
    pub channel_id: ChannelId,
    pub before: Vec<AutomationPoint>,
    pub after: Vec<AutomationPoint>,
    pub max_abs_delta_db: f64,
    pub affected_points: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalescePreview {
    pub preview_id: u64,
    pub group_id: VcaGroupId,
    pub scope: CoalesceScope,
    pub base_revision: u64,
    pub vca_before: Vec<AutomationPoint>,
    pub vca_after: Vec<AutomationPoint>,
    pub member_diffs: Vec<CoalesceChannelDiff>,
    pub skipped_decoupled: Vec<ChannelId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceReceipt {
    pub group_id: VcaGroupId,
    pub committed_revision: u64,
    pub rollback_token: u64,
    pub coalesced_channels: usize,
    pub skipped_decoupled: usize,
}

#[derive(Debug, Clone, PartialEq)]
struct CoalesceSnapshot {
    rollback_token: u64,
    group_id: VcaGroupId,
    before_revision: u64,
    after_revision: u64,
    vca_before: Vec<AutomationPoint>,
    members_before: BTreeMap<ChannelId, Vec<AutomationPoint>>,
}

#[derive(Debug, Clone)]
pub struct VcaMixerSpec {
    groups: BTreeMap<VcaGroupId, VcaGroup>,
    channels: BTreeMap<ChannelId, ChannelStrip>,
    spill_mode: SpillMode,
    revision: u64,
    next_preview_id: u64,
    next_rollback_token: u64,
    pending_previews: BTreeMap<u64, CoalescePreview>,
    rollback_snapshots: BTreeMap<u64, CoalesceSnapshot>,
}

impl Default for VcaMixerSpec {
    fn default() -> Self {
        Self::new(SpillMode::Exclusive)
    }
}

pub fn clamp_gain_db(value_db: f64) -> Result<(f64, bool), VcaSpecError> {
    if !value_db.is_finite() {
        return Err(VcaSpecError::NonFiniteGainValue);
    }
    if value_db < MIN_GAIN_DB {
        Ok((MIN_GAIN_DB, true))
    } else if value_db > MAX_GAIN_DB {
        Ok((MAX_GAIN_DB, true))
    } else {
        Ok((value_db, false))
    }
}

pub fn db_to_linear(value_db: f64) -> Result<f64, VcaSpecError> {
    let (clamped, _) = clamp_gain_db(value_db)?;
    if clamped <= SILENCE_FLOOR_DB {
        Ok(0.0)
    } else {
        Ok(10.0_f64.powf(clamped / 20.0))
    }
}

pub fn resolve_gain_db(
    base_db: f64,
    vca_offset_db: f64,
    mode: GainMode,
    target_db: f64,
) -> Result<(f64, bool), VcaSpecError> {
    match mode {
        GainMode::Relative => {
            if !base_db.is_finite() || !vca_offset_db.is_finite() {
                return Err(VcaSpecError::NonFiniteGainValue);
            }
            clamp_gain_db(base_db + vca_offset_db)
        }
        GainMode::Absolute => clamp_gain_db(target_db),
    }
}

fn normalize_and_validate_curve(
    points: &[AutomationPoint],
) -> Result<Vec<AutomationPoint>, VcaSpecError> {
    let mut normalized: Vec<AutomationPoint> = Vec::with_capacity(points.len());
    for point in points {
        if !point.value_db.is_finite() {
            return Err(VcaSpecError::NonFiniteAutomationValue);
        }
        let (clamped, _) = clamp_gain_db(point.value_db)?;
        normalized.push(AutomationPoint {
            tick: point.tick,
            value_db: clamped,
        });
    }
    normalized.sort_by_key(|point| point.tick);
    for pair in normalized.windows(2) {
        if pair[0].tick == pair[1].tick {
            return Err(VcaSpecError::DuplicateAutomationTick);
        }
    }
    Ok(normalized)
}

fn sample_curve_db(points: &[AutomationPoint], tick: u64, fallback_db: f64) -> f64 {
    if points.is_empty() {
        return fallback_db;
    }
    if tick <= points[0].tick {
        return points[0].value_db;
    }
    let last_index = points.len() - 1;
    if tick >= points[last_index].tick {
        return points[last_index].value_db;
    }
    for pair in points.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if tick == left.tick {
            return left.value_db;
        }
        if tick == right.tick {
            return right.value_db;
        }
        if tick > left.tick && tick < right.tick {
            let span = (right.tick - left.tick) as f64;
            let ratio = (tick - left.tick) as f64 / span;
            return left.value_db + (right.value_db - left.value_db) * ratio;
        }
    }
    fallback_db
}

impl VcaMixerSpec {
    pub fn new(spill_mode: SpillMode) -> Self {
        Self {
            groups: BTreeMap::new(),
            channels: BTreeMap::new(),
            spill_mode,
            revision: 0,
            next_preview_id: 1,
            next_rollback_token: 1,
            pending_previews: BTreeMap::new(),
            rollback_snapshots: BTreeMap::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn spill_mode(&self) -> SpillMode {
        self.spill_mode
    }

    pub fn set_spill_mode(&mut self, spill_mode: SpillMode) {
        self.spill_mode = spill_mode;
    }

    pub fn add_group(
        &mut self,
        id: VcaGroupId,
        name: &str,
        parent: Option<VcaGroupId>,
    ) -> Result<(), VcaSpecError> {
        if self.groups.contains_key(&id) {
            return Err(VcaSpecError::DuplicateGroupId);
        }
        if name.trim().is_empty() {
            return Err(VcaSpecError::EmptyGroupName);
        }
        if let Some(parent_id) = parent {
            if parent_id == id {
                return Err(VcaSpecError::SelfParentingNotAllowed);
            }
            if !self.groups.contains_key(&parent_id) {
                return Err(VcaSpecError::ParentGroupNotFound);
            }
            let parent_depth = self.nesting_depth(parent_id)?;
            if parent_depth + 1 > MAX_VCA_NESTING_DEPTH {
                return Err(VcaSpecError::MaxNestingDepthExceeded);
            }
        }
        self.groups.insert(
            id,
            VcaGroup {
                id,
                name: name.trim().to_string(),
                parent,
                gain_db: UNITY_GAIN_DB,
                mute: false,
                solo: false,
                spill: SpillState::Collapsed,
                members: BTreeSet::new(),
                automation: Vec::new(),
            },
        );
        self.bump_revision();
        Ok(())
    }

    pub fn remove_group(&mut self, id: VcaGroupId) -> Result<(), VcaSpecError> {
        if !self.groups.contains_key(&id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        let has_child_group = self.groups.values().any(|group| group.parent == Some(id));
        if has_child_group {
            return Err(VcaSpecError::GroupHasNestedChildren);
        }
        if let Some(removed) = self.groups.remove(&id) {
            for member_id in removed.members {
                if let Some(channel) = self.channels.get_mut(&member_id)
                    && channel.assigned_group == Some(id)
                {
                    channel.assigned_group = None;
                }
            }
        }
        self.bump_revision();
        Ok(())
    }

    pub fn reparent_group(
        &mut self,
        id: VcaGroupId,
        new_parent: Option<VcaGroupId>,
    ) -> Result<(), VcaSpecError> {
        if !self.groups.contains_key(&id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        if let Some(parent_id) = new_parent {
            if parent_id == id {
                return Err(VcaSpecError::SelfParentingNotAllowed);
            }
            if !self.groups.contains_key(&parent_id) {
                return Err(VcaSpecError::ParentGroupNotFound);
            }
            self.ensure_no_cycle_if_reparented(id, parent_id)?;
            let parent_depth = self.nesting_depth(parent_id)?;
            let subtree_height = self.subtree_height(id)?;
            if parent_depth + 1 + subtree_height > MAX_VCA_NESTING_DEPTH {
                return Err(VcaSpecError::MaxNestingDepthExceeded);
            }
        }
        if let Some(group) = self.groups.get_mut(&id) {
            group.parent = new_parent;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn add_channel(
        &mut self,
        id: ChannelId,
        name: &str,
        base_fader_db: f64,
    ) -> Result<(), VcaSpecError> {
        if self.channels.contains_key(&id) {
            return Err(VcaSpecError::DuplicateChannelId);
        }
        if name.trim().is_empty() {
            return Err(VcaSpecError::EmptyChannelName);
        }
        let (clamped, _) = clamp_gain_db(base_fader_db)?;
        self.channels.insert(
            id,
            ChannelStrip {
                id,
                name: name.trim().to_string(),
                base_fader_db: clamped,
                mute: false,
                solo: false,
                solo_safe: false,
                decoupled: false,
                assigned_group: None,
                automation: Vec::new(),
            },
        );
        self.bump_revision();
        Ok(())
    }

    pub fn assign_channel(
        &mut self,
        channel_id: ChannelId,
        group_id: VcaGroupId,
    ) -> Result<(), VcaSpecError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(VcaSpecError::ChannelNotFound);
        }
        if !self.groups.contains_key(&group_id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        let previous = self
            .channels
            .get(&channel_id)
            .and_then(|channel| channel.assigned_group);
        if let Some(prev_id) = previous
            && prev_id != group_id
            && let Some(prev_group) = self.groups.get_mut(&prev_id)
        {
            prev_group.members.remove(&channel_id);
        }
        if let Some(target_group) = self.groups.get_mut(&group_id) {
            target_group.members.insert(channel_id);
        }
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.assigned_group = Some(group_id);
        }
        self.bump_revision();
        Ok(())
    }

    pub fn unassign_channel(&mut self, channel_id: ChannelId) -> Result<(), VcaSpecError> {
        let previous = self
            .channels
            .get(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?
            .assigned_group;
        if let Some(prev_id) = previous
            && let Some(prev_group) = self.groups.get_mut(&prev_id)
        {
            prev_group.members.remove(&channel_id);
        }
        if let Some(channel) = self.channels.get_mut(&channel_id) {
            channel.assigned_group = None;
        }
        self.bump_revision();
        Ok(())
    }

    pub fn set_group_gain_db(
        &mut self,
        group_id: VcaGroupId,
        value_db: f64,
    ) -> Result<f64, VcaSpecError> {
        let (clamped, _) = clamp_gain_db(value_db)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        group.gain_db = clamped;
        self.bump_revision();
        Ok(clamped)
    }

    pub fn set_group_mute(&mut self, group_id: VcaGroupId, mute: bool) -> Result<(), VcaSpecError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        group.mute = mute;
        self.bump_revision();
        Ok(())
    }

    pub fn set_group_solo(&mut self, group_id: VcaGroupId, solo: bool) -> Result<(), VcaSpecError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        group.solo = solo;
        self.bump_revision();
        Ok(())
    }

    pub fn set_channel_fader_db(
        &mut self,
        channel_id: ChannelId,
        value_db: f64,
    ) -> Result<f64, VcaSpecError> {
        let (clamped, _) = clamp_gain_db(value_db)?;
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        channel.base_fader_db = clamped;
        self.bump_revision();
        Ok(clamped)
    }

    pub fn set_channel_mute(
        &mut self,
        channel_id: ChannelId,
        mute: bool,
    ) -> Result<(), VcaSpecError> {
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        channel.mute = mute;
        self.bump_revision();
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        channel_id: ChannelId,
        solo: bool,
    ) -> Result<(), VcaSpecError> {
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        channel.solo = solo;
        self.bump_revision();
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        channel_id: ChannelId,
        solo_safe: bool,
    ) -> Result<(), VcaSpecError> {
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        channel.solo_safe = solo_safe;
        self.bump_revision();
        Ok(())
    }

    pub fn decouple_channel(&mut self, channel_id: ChannelId) -> Result<(), VcaSpecError> {
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        if channel.decoupled {
            return Err(VcaSpecError::ChannelAlreadyDecoupled);
        }
        channel.decoupled = true;
        self.bump_revision();
        Ok(())
    }

    pub fn recouple_channel(&mut self, channel_id: ChannelId) -> Result<(), VcaSpecError> {
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        if !channel.decoupled {
            return Err(VcaSpecError::ChannelAlreadyCoupled);
        }
        channel.decoupled = false;
        self.bump_revision();
        Ok(())
    }

    pub fn set_group_automation(
        &mut self,
        group_id: VcaGroupId,
        points: &[AutomationPoint],
    ) -> Result<(), VcaSpecError> {
        let normalized = normalize_and_validate_curve(points)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        group.automation = normalized;
        self.bump_revision();
        Ok(())
    }

    pub fn set_channel_automation(
        &mut self,
        channel_id: ChannelId,
        points: &[AutomationPoint],
    ) -> Result<(), VcaSpecError> {
        let normalized = normalize_and_validate_curve(points)?;
        let channel = self
            .channels
            .get_mut(&channel_id)
            .ok_or(VcaSpecError::ChannelNotFound)?;
        channel.automation = normalized;
        self.bump_revision();
        Ok(())
    }

    pub fn ancestor_chain(&self, group_id: VcaGroupId) -> Result<Vec<VcaGroupId>, VcaSpecError> {
        if !self.groups.contains_key(&group_id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        let mut cursor = Some(group_id);
        while let Some(current_id) = cursor {
            if !visited.insert(current_id) {
                return Err(VcaSpecError::CycleDetected);
            }
            if visited.len() > MAX_VCA_NESTING_DEPTH + 1 {
                return Err(VcaSpecError::MaxNestingDepthExceeded);
            }
            let group = self
                .groups
                .get(&current_id)
                .ok_or(VcaSpecError::ParentGroupNotFound)?;
            chain.push(current_id);
            cursor = group.parent;
        }
        Ok(chain)
    }

    pub fn nesting_depth(&self, group_id: VcaGroupId) -> Result<usize, VcaSpecError> {
        let chain = self.ancestor_chain(group_id)?;
        Ok(chain.len().saturating_sub(1))
    }

    pub fn descendant_groups(&self, root_id: VcaGroupId) -> Result<Vec<VcaGroupId>, VcaSpecError> {
        if !self.groups.contains_key(&root_id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        let mut result = Vec::new();
        self.collect_descendants(root_id, &mut BTreeSet::new(), &mut result)?;
        Ok(result)
    }

    pub fn expand_spill(
        &mut self,
        group_id: VcaGroupId,
        include_nested: bool,
    ) -> Result<(), VcaSpecError> {
        if !self.groups.contains_key(&group_id) {
            return Err(VcaSpecError::GroupNotFound);
        }
        if self.spill_mode == SpillMode::Exclusive {
            for group in self.groups.values_mut() {
                group.spill = SpillState::Collapsed;
            }
        }
        if let Some(group) = self.groups.get_mut(&group_id) {
            group.spill = SpillState::Expanded { include_nested };
        }
        self.bump_revision();
        Ok(())
    }

    pub fn collapse_spill(&mut self, group_id: VcaGroupId) -> Result<(), VcaSpecError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        group.spill = SpillState::Collapsed;
        self.bump_revision();
        Ok(())
    }

    pub fn collapse_all_spills(&mut self) {
        for group in self.groups.values_mut() {
            group.spill = SpillState::Collapsed;
        }
        self.bump_revision();
    }

    pub fn spill_view(&self) -> Result<Vec<SpillEntry>, VcaSpecError> {
        let mut entries = Vec::new();
        let mut expanded_roots = Vec::new();
        for group in self.groups.values() {
            if let SpillState::Expanded { include_nested } = group.spill {
                expanded_roots.push((group.id, include_nested));
            }
        }
        let mut emitted_groups = BTreeSet::new();
        for (root_id, include_nested) in expanded_roots {
            self.append_spill_entries(root_id, include_nested, &mut emitted_groups, &mut entries)?;
        }
        Ok(entries)
    }

    pub fn evaluate_channel(
        &self,
        channel_id: ChannelId,
    ) -> Result<EffectiveChannelState, VcaSpecError> {
        let states = self.evaluate_all_channels()?;
        states
            .get(&channel_id)
            .copied()
            .ok_or(VcaSpecError::ChannelNotFound)
    }

    pub fn evaluate_all_channels(
        &self,
    ) -> Result<BTreeMap<ChannelId, EffectiveChannelState>, VcaSpecError> {
        let mut preliminary: BTreeMap<ChannelId, (f64, f64, bool, bool)> = BTreeMap::new();
        let mut any_solo_active = false;

        for channel in self.channels.values() {
            let mut offset_db = 0.0;
            let mut inherited_mute = false;
            let mut inherited_solo = false;

            if !channel.decoupled
                && let Some(group_id) = channel.assigned_group
            {
                let chain = self.ancestor_chain(group_id)?;
                for ancestor_id in chain {
                    let group = self
                        .groups
                        .get(&ancestor_id)
                        .ok_or(VcaSpecError::GroupNotFound)?;
                    offset_db += group.gain_db;
                    if group.mute {
                        inherited_mute = true;
                    }
                    if group.solo {
                        inherited_solo = true;
                    }
                }
            }

            let effective_mute = channel.mute || inherited_mute;
            let effective_solo = channel.solo || inherited_solo;
            if effective_solo {
                any_solo_active = true;
            }
            preliminary.insert(
                channel.id,
                (
                    offset_db,
                    channel.base_fader_db,
                    effective_mute,
                    effective_solo,
                ),
            );
        }

        let mut evaluated = BTreeMap::new();
        for channel in self.channels.values() {
            if let Some(&(vca_offset_db, base_fader_db, effective_mute, effective_solo)) =
                preliminary.get(&channel.id)
            {
                let raw_gain_db = base_fader_db + vca_offset_db;
                let (effective_gain_db, gain_clamped) = clamp_gain_db(raw_gain_db)?;
                let linear_amplitude = db_to_linear(effective_gain_db)?;
                let muted_by_solo_in_place =
                    any_solo_active && !effective_solo && !channel.solo_safe;
                let audible = !effective_mute && !muted_by_solo_in_place;
                evaluated.insert(
                    channel.id,
                    EffectiveChannelState {
                        channel_id: channel.id,
                        base_fader_db,
                        vca_offset_db,
                        raw_gain_db,
                        effective_gain_db,
                        gain_clamped,
                        linear_amplitude,
                        effective_mute,
                        effective_solo,
                        muted_by_solo_in_place,
                        audible,
                        decoupled: channel.decoupled,
                    },
                );
            }
        }
        Ok(evaluated)
    }

    pub fn preview_coalesce(
        &mut self,
        group_id: VcaGroupId,
        scope: CoalesceScope,
    ) -> Result<CoalescePreview, VcaSpecError> {
        scope.validate()?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        let vca_before = group.automation.clone();
        let mut vca_after = vca_before.clone();
        for point in &mut vca_after {
            if scope.contains(point.tick) {
                point.value_db = UNITY_GAIN_DB;
            }
        }

        let mut member_diffs = Vec::new();
        let mut skipped_decoupled = Vec::new();
        for &member_id in &group.members {
            let channel = self
                .channels
                .get(&member_id)
                .ok_or(VcaSpecError::ChannelNotFound)?;
            if channel.decoupled {
                skipped_decoupled.push(member_id);
                continue;
            }
            let before = channel.automation.clone();
            let mut ticks = BTreeSet::new();
            for point in &before {
                if scope.contains(point.tick) {
                    ticks.insert(point.tick);
                }
            }
            for point in &vca_before {
                if scope.contains(point.tick) {
                    ticks.insert(point.tick);
                }
            }

            let mut after_map: BTreeMap<u64, f64> = BTreeMap::new();
            for point in &before {
                after_map.insert(point.tick, point.value_db);
            }

            let mut max_abs_delta_db = 0.0_f64;
            let mut affected_points = 0usize;
            for tick in ticks {
                let member_db = sample_curve_db(&before, tick, channel.base_fader_db);
                let delta_db = sample_curve_db(&vca_before, tick, group.gain_db);
                let (merged_db, _) = clamp_gain_db(member_db + delta_db)?;
                let abs_delta = (merged_db - member_db).abs();
                if abs_delta > max_abs_delta_db {
                    max_abs_delta_db = abs_delta;
                }
                affected_points += 1;
                after_map.insert(tick, merged_db);
            }

            let after: Vec<AutomationPoint> = after_map
                .into_iter()
                .map(|(tick, value_db)| AutomationPoint { tick, value_db })
                .collect();

            member_diffs.push(CoalesceChannelDiff {
                channel_id: member_id,
                before,
                after,
                max_abs_delta_db,
                affected_points,
            });
        }

        let preview_id = self.next_preview_id;
        self.next_preview_id = self.next_preview_id.saturating_add(1);
        let preview = CoalescePreview {
            preview_id,
            group_id,
            scope,
            base_revision: self.revision,
            vca_before,
            vca_after,
            member_diffs,
            skipped_decoupled,
        };
        self.pending_previews.insert(preview_id, preview.clone());
        Ok(preview)
    }

    pub fn commit_coalesce(&mut self, preview_id: u64) -> Result<CoalesceReceipt, VcaSpecError> {
        let preview = self
            .pending_previews
            .get(&preview_id)
            .ok_or(VcaSpecError::PreviewNotFound)?
            .clone();
        if preview.base_revision != self.revision {
            return Err(VcaSpecError::PreviewRevisionMismatch);
        }
        self.pending_previews.remove(&preview_id);

        let before_revision = self.revision;
        let mut members_before = BTreeMap::new();
        for diff in &preview.member_diffs {
            members_before.insert(diff.channel_id, diff.before.clone());
        }

        if let Some(group) = self.groups.get_mut(&preview.group_id) {
            group.automation = preview.vca_after.clone();
            if preview.scope == CoalesceScope::EntireTimeline {
                group.gain_db = UNITY_GAIN_DB;
            }
        }
        for diff in &preview.member_diffs {
            if let Some(channel) = self.channels.get_mut(&diff.channel_id) {
                channel.automation = diff.after.clone();
            }
        }

        self.bump_revision();
        let after_revision = self.revision;
        let rollback_token = self.next_rollback_token;
        self.next_rollback_token = self.next_rollback_token.saturating_add(1);
        self.rollback_snapshots.insert(
            rollback_token,
            CoalesceSnapshot {
                rollback_token,
                group_id: preview.group_id,
                before_revision,
                after_revision,
                vca_before: preview.vca_before,
                members_before,
            },
        );

        Ok(CoalesceReceipt {
            group_id: preview.group_id,
            committed_revision: after_revision,
            rollback_token,
            coalesced_channels: preview.member_diffs.len(),
            skipped_decoupled: preview.skipped_decoupled.len(),
        })
    }

    pub fn rollback_coalesce(&mut self, rollback_token: u64) -> Result<u64, VcaSpecError> {
        let snapshot = self
            .rollback_snapshots
            .get(&rollback_token)
            .ok_or(VcaSpecError::RollbackSnapshotNotFound)?
            .clone();
        if snapshot.after_revision != self.revision {
            return Err(VcaSpecError::RollbackRevisionMismatch);
        }
        self.rollback_snapshots.remove(&rollback_token);

        if let Some(group) = self.groups.get_mut(&snapshot.group_id) {
            group.automation = snapshot.vca_before;
        }
        for (channel_id, curve) in snapshot.members_before {
            if let Some(channel) = self.channels.get_mut(&channel_id) {
                channel.automation = curve;
            }
        }
        self.revision = snapshot.before_revision;
        Ok(self.revision)
    }

    pub fn group(&self, group_id: VcaGroupId) -> Option<&VcaGroup> {
        self.groups.get(&group_id)
    }

    pub fn channel(&self, channel_id: ChannelId) -> Option<&ChannelStrip> {
        self.channels.get(&channel_id)
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn ensure_no_cycle_if_reparented(
        &self,
        group_id: VcaGroupId,
        candidate_parent: VcaGroupId,
    ) -> Result<(), VcaSpecError> {
        let chain = self.ancestor_chain(candidate_parent)?;
        if chain.contains(&group_id) {
            return Err(VcaSpecError::CycleDetected);
        }
        Ok(())
    }

    fn subtree_height(&self, root_id: VcaGroupId) -> Result<usize, VcaSpecError> {
        let mut max_child_height = 0usize;
        let children: Vec<VcaGroupId> = self
            .groups
            .values()
            .filter(|group| group.parent == Some(root_id))
            .map(|group| group.id)
            .collect();
        for child_id in children {
            let child_height = self.subtree_height(child_id)? + 1;
            if child_height > max_child_height {
                max_child_height = child_height;
            }
        }
        Ok(max_child_height)
    }

    fn collect_descendants(
        &self,
        parent_id: VcaGroupId,
        visited: &mut BTreeSet<VcaGroupId>,
        output: &mut Vec<VcaGroupId>,
    ) -> Result<(), VcaSpecError> {
        if !visited.insert(parent_id) {
            return Err(VcaSpecError::CycleDetected);
        }
        let children: Vec<VcaGroupId> = self
            .groups
            .values()
            .filter(|group| group.parent == Some(parent_id))
            .map(|group| group.id)
            .collect();
        for child_id in children {
            output.push(child_id);
            self.collect_descendants(child_id, visited, output)?;
        }
        Ok(())
    }

    fn append_spill_entries(
        &self,
        group_id: VcaGroupId,
        include_nested: bool,
        emitted_groups: &mut BTreeSet<VcaGroupId>,
        entries: &mut Vec<SpillEntry>,
    ) -> Result<(), VcaSpecError> {
        if !emitted_groups.insert(group_id) {
            return Ok(());
        }
        let depth = self.nesting_depth(group_id)?;
        let group = self
            .groups
            .get(&group_id)
            .ok_or(VcaSpecError::GroupNotFound)?;
        entries.push(SpillEntry::VcaMaster { group_id, depth });
        for &member_id in &group.members {
            let channel = self
                .channels
                .get(&member_id)
                .ok_or(VcaSpecError::ChannelNotFound)?;
            entries.push(SpillEntry::MemberChannel {
                channel_id: member_id,
                owner_group: group_id,
                depth: depth + 1,
                decoupled: channel.decoupled,
            });
        }
        if include_nested {
            let children: Vec<VcaGroupId> = self
                .groups
                .values()
                .filter(|item| item.parent == Some(group_id))
                .map(|item| item.id)
                .collect();
            for child_id in children {
                self.append_spill_entries(child_id, true, emitted_groups, entries)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
