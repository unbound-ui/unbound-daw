use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpillError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidNumericValue {
        field: &'static str,
    },
    DuplicateVcaGroup {
        group_id: String,
    },
    DuplicateMemberChannel {
        channel_id: String,
    },
    UnknownVcaGroup {
        group_id: String,
    },
    UnknownMemberChannel {
        channel_id: String,
    },
    MemberAlreadyBound {
        channel_id: String,
        existing_group_id: String,
    },
    GroupMemberLimitExceeded {
        group_id: String,
        limit: usize,
    },
    NestedSpillDepthExceeded {
        max_depth: usize,
    },
    CycleDetected {
        group_id: String,
    },
    InvalidGainRange {
        value_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidTrimOffset {
        value_db: f64,
        limit_db: f64,
    },
    EmptySpillStack,
    SpillLocked {
        group_id: String,
    },
    LinkConflict {
        channel_id: String,
        reason: String,
    },
}

impl fmt::Display for VcaSpillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {} 不能为空", field)
            }
            Self::InvalidNumericValue { field } => {
                write!(f, "字段 {} 数值无效", field)
            }
            Self::DuplicateVcaGroup { group_id } => {
                write!(f, "VCA 编组已存在：{}", group_id)
            }
            Self::DuplicateMemberChannel { channel_id } => {
                write!(f, "通道已注册：{}", channel_id)
            }
            Self::UnknownVcaGroup { group_id } => {
                write!(f, "未找到 VCA 编组：{}", group_id)
            }
            Self::UnknownMemberChannel { channel_id } => {
                write!(f, "未找到通道：{}", channel_id)
            }
            Self::MemberAlreadyBound {
                channel_id,
                existing_group_id,
            } => {
                write!(f, "通道 {} 已绑定到编组 {}", channel_id, existing_group_id)
            }
            Self::GroupMemberLimitExceeded { group_id, limit } => {
                write!(f, "编组 {} 成员数量超出上限 {}", group_id, limit)
            }
            Self::NestedSpillDepthExceeded { max_depth } => {
                write!(f, "嵌套溢出展开深度超出上限 {}", max_depth)
            }
            Self::CycleDetected { group_id } => {
                write!(f, "检测到 VCA 编组层级环路：{}", group_id)
            }
            Self::InvalidGainRange {
                value_db,
                min_db,
                max_db,
            } => {
                write!(
                    f,
                    "推子增益 {:.2} dB 超出允许范围 [{:.2}, {:.2}]",
                    value_db, min_db, max_db
                )
            }
            Self::InvalidTrimOffset { value_db, limit_db } => {
                write!(
                    f,
                    "成员微调偏移 {:.2} dB 超出对称上限 {:.2} dB",
                    value_db, limit_db
                )
            }
            Self::EmptySpillStack => {
                write!(f, "当前没有可折叠的溢出展开编组")
            }
            Self::SpillLocked { group_id } => {
                write!(f, "编组 {} 已锁定溢出视图状态", group_id)
            }
            Self::LinkConflict { channel_id, reason } => {
                write!(f, "通道 {} 联动冲突：{}", channel_id, reason)
            }
        }
    }
}

impl std::error::Error for VcaSpillError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VcaLinkMode {
    RelativeOffset,
    AbsoluteFollow,
    UnityTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpillVisibilityState {
    Collapsed,
    Expanded,
    Pinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    AudioTrack,
    BusAux,
    InstrumentTrack,
    VcaMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MuteLinkPolicy {
    FollowMaster,
    Independent,
    OverrideUnlessSoloed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloLinkPolicy {
    SoloInPlaceGroup,
    MasterOnly,
    MemberPropagate,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FaderLinkOperation {
    MoveMasterDb { delta_db: f64 },
    SetMasterDb { target_db: f64 },
    SetMemberTrimDb { channel_id: String, trim_db: f64 },
    SetMasterMute { muted: bool },
    SetMasterSolo { soloed: bool },
    ToggleSpill { include_nested: bool },
    CollapseAll,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaPolicy {
    pub min_db: f64,
    pub max_db: f64,
    pub max_trim_db: f64,
    pub max_members_per_group: usize,
    pub max_spill_depth: usize,
    pub mute_policy: MuteLinkPolicy,
    pub solo_policy: SoloLinkPolicy,
    pub link_mode: VcaLinkMode,
}

impl Default for VcaPolicy {
    fn default() -> Self {
        Self {
            min_db: -120.0,
            max_db: 12.0,
            max_trim_db: 24.0,
            max_members_per_group: 64,
            max_spill_depth: 4,
            mute_policy: MuteLinkPolicy::FollowMaster,
            solo_policy: SoloLinkPolicy::SoloInPlaceGroup,
            link_mode: VcaLinkMode::RelativeOffset,
        }
    }
}

impl VcaPolicy {
    pub fn validate(&self) -> Result<(), VcaSpillError> {
        if !self.min_db.is_finite() {
            return Err(VcaSpillError::InvalidNumericValue { field: "min_db" });
        }
        if !self.max_db.is_finite() {
            return Err(VcaSpillError::InvalidNumericValue { field: "max_db" });
        }
        if !self.max_trim_db.is_finite() || self.max_trim_db < 0.0 {
            return Err(VcaSpillError::InvalidNumericValue {
                field: "max_trim_db",
            });
        }
        if self.min_db >= self.max_db {
            return Err(VcaSpillError::InvalidGainRange {
                value_db: self.min_db,
                min_db: self.min_db,
                max_db: self.max_db,
            });
        }
        if self.max_members_per_group == 0 {
            return Err(VcaSpillError::InvalidNumericValue {
                field: "max_members_per_group",
            });
        }
        if self.max_spill_depth == 0 {
            return Err(VcaSpillError::InvalidNumericValue {
                field: "max_spill_depth",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelStripState {
    pub channel_id: String,
    pub label: String,
    pub role: ChannelRole,
    pub base_fader_db: f64,
    pub trim_offset_db: f64,
    pub effective_fader_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub master_muted: bool,
    pub master_soloed: bool,
    pub parent_vca_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroupSpec {
    pub group_id: String,
    pub label: String,
    pub master_fader_db: f64,
    pub master_muted: bool,
    pub master_soloed: bool,
    pub spill_state: SpillVisibilityState,
    pub spill_locked: bool,
    pub parent_group_id: Option<String>,
    pub member_ids: BTreeSet<String>,
    pub policy: VcaPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillFrame {
    pub group_id: String,
    pub depth: usize,
    pub expanded_member_ids: Vec<String>,
    pub hidden_channel_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderLinkSnapshot {
    pub group_id: String,
    pub master_fader_db: f64,
    pub master_muted: bool,
    pub master_soloed: bool,
    pub spill_state: SpillVisibilityState,
    pub effective_members: BTreeMap<String, f64>,
    pub effective_mutes: BTreeMap<String, bool>,
    pub effective_solos: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Default)]
pub struct VcaSpillMixerState {
    groups: BTreeMap<String, VcaGroupSpec>,
    channels: BTreeMap<String, ChannelStripState>,
    spill_stack: Vec<String>,
    revision: u64,
}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), VcaSpillError> {
    if value.trim().is_empty() {
        return Err(VcaSpillError::EmptyIdentifier { field });
    }
    Ok(())
}

fn clamp_db(value: f64, min_db: f64, max_db: f64) -> f64 {
    if value < min_db {
        min_db
    } else if value > max_db {
        max_db
    } else {
        value
    }
}

fn compute_effective_fader(
    mode: VcaLinkMode,
    base_db: f64,
    trim_db: f64,
    master_db: f64,
    min_db: f64,
    max_db: f64,
) -> f64 {
    let raw = match mode {
        VcaLinkMode::RelativeOffset => base_db + master_db + trim_db,
        VcaLinkMode::AbsoluteFollow => master_db + trim_db,
        VcaLinkMode::UnityTrim => base_db + trim_db,
    };
    clamp_db(raw, min_db, max_db)
}

fn compute_effective_mute(
    policy: MuteLinkPolicy,
    channel_muted: bool,
    channel_soloed: bool,
    master_muted: bool,
) -> bool {
    match policy {
        MuteLinkPolicy::FollowMaster => channel_muted || master_muted,
        MuteLinkPolicy::Independent => channel_muted,
        MuteLinkPolicy::OverrideUnlessSoloed => {
            if channel_soloed {
                channel_muted
            } else {
                channel_muted || master_muted
            }
        }
    }
}

fn compute_effective_solo(
    policy: SoloLinkPolicy,
    channel_soloed: bool,
    master_soloed: bool,
) -> bool {
    match policy {
        SoloLinkPolicy::SoloInPlaceGroup => channel_soloed || master_soloed,
        SoloLinkPolicy::MasterOnly => master_soloed,
        SoloLinkPolicy::MemberPropagate => channel_soloed || master_soloed,
    }
}

impl VcaSpillMixerState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn spill_stack(&self) -> &[String] {
        &self.spill_stack
    }

    pub fn group(&self, group_id: &str) -> Option<&VcaGroupSpec> {
        self.groups.get(group_id)
    }

    pub fn channel(&self, channel_id: &str) -> Option<&ChannelStripState> {
        self.channels.get(channel_id)
    }

    pub fn register_channel(
        &mut self,
        channel_id: &str,
        label: &str,
        role: ChannelRole,
        base_fader_db: f64,
    ) -> Result<(), VcaSpillError> {
        validate_non_empty("channel_id", channel_id)?;
        validate_non_empty("label", label)?;
        if !base_fader_db.is_finite() {
            return Err(VcaSpillError::InvalidNumericValue {
                field: "base_fader_db",
            });
        }
        if self.channels.contains_key(channel_id) {
            return Err(VcaSpillError::DuplicateMemberChannel {
                channel_id: channel_id.to_owned(),
            });
        }
        let strip = ChannelStripState {
            channel_id: channel_id.to_owned(),
            label: label.to_owned(),
            role,
            base_fader_db,
            trim_offset_db: 0.0,
            effective_fader_db: base_fader_db,
            muted: false,
            soloed: false,
            master_muted: false,
            master_soloed: false,
            parent_vca_id: None,
        };
        self.channels.insert(channel_id.to_owned(), strip);
        self.revision += 1;
        Ok(())
    }

    pub fn create_group(
        &mut self,
        group_id: &str,
        label: &str,
        master_fader_db: f64,
        policy: VcaPolicy,
        parent_group_id: Option<&str>,
    ) -> Result<(), VcaSpillError> {
        validate_non_empty("group_id", group_id)?;
        validate_non_empty("label", label)?;
        policy.validate()?;
        if !master_fader_db.is_finite() {
            return Err(VcaSpillError::InvalidNumericValue {
                field: "master_fader_db",
            });
        }
        if master_fader_db < policy.min_db || master_fader_db > policy.max_db {
            return Err(VcaSpillError::InvalidGainRange {
                value_db: master_fader_db,
                min_db: policy.min_db,
                max_db: policy.max_db,
            });
        }
        if self.groups.contains_key(group_id) {
            return Err(VcaSpillError::DuplicateVcaGroup {
                group_id: group_id.to_owned(),
            });
        }
        let parent_owned = if let Some(pid) = parent_group_id {
            validate_non_empty("parent_group_id", pid)?;
            if pid == group_id {
                return Err(VcaSpillError::CycleDetected {
                    group_id: group_id.to_owned(),
                });
            }
            if !self.groups.contains_key(pid) {
                return Err(VcaSpillError::UnknownVcaGroup {
                    group_id: pid.to_owned(),
                });
            }
            let depth = self.group_depth(pid)? + 1;
            if depth > policy.max_spill_depth {
                return Err(VcaSpillError::NestedSpillDepthExceeded {
                    max_depth: policy.max_spill_depth,
                });
            }
            Some(pid.to_owned())
        } else {
            None
        };

        let spec = VcaGroupSpec {
            group_id: group_id.to_owned(),
            label: label.to_owned(),
            master_fader_db,
            master_muted: false,
            master_soloed: false,
            spill_state: SpillVisibilityState::Collapsed,
            spill_locked: false,
            parent_group_id: parent_owned,
            member_ids: BTreeSet::new(),
            policy,
        };
        self.groups.insert(group_id.to_owned(), spec);
        self.revision += 1;
        Ok(())
    }

    pub fn assign_member(&mut self, group_id: &str, channel_id: &str) -> Result<(), VcaSpillError> {
        let group = self
            .groups
            .get(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        if group.member_ids.len() >= group.policy.max_members_per_group
            && !group.member_ids.contains(channel_id)
        {
            return Err(VcaSpillError::GroupMemberLimitExceeded {
                group_id: group_id.to_owned(),
                limit: group.policy.max_members_per_group,
            });
        }
        let strip =
            self.channels
                .get(channel_id)
                .ok_or_else(|| VcaSpillError::UnknownMemberChannel {
                    channel_id: channel_id.to_owned(),
                })?;
        if strip.role == ChannelRole::VcaMaster {
            return Err(VcaSpillError::LinkConflict {
                channel_id: channel_id.to_owned(),
                reason: "VCA 主控通道不能作为普通成员加入其他编组".to_owned(),
            });
        }
        if let Some(existing) = &strip.parent_vca_id {
            if existing != group_id {
                return Err(VcaSpillError::MemberAlreadyBound {
                    channel_id: channel_id.to_owned(),
                    existing_group_id: existing.clone(),
                });
            }
        }
        if let Some(g) = self.groups.get_mut(group_id) {
            g.member_ids.insert(channel_id.to_owned());
        }
        if let Some(c) = self.channels.get_mut(channel_id) {
            c.parent_vca_id = Some(group_id.to_owned());
        }
        self.recompute_group_members(group_id)?;
        self.revision += 1;
        Ok(())
    }

    pub fn remove_member(&mut self, group_id: &str, channel_id: &str) -> Result<(), VcaSpillError> {
        let g = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        if !g.member_ids.remove(channel_id) {
            return Err(VcaSpillError::UnknownMemberChannel {
                channel_id: channel_id.to_owned(),
            });
        }
        if let Some(c) = self.channels.get_mut(channel_id) {
            c.parent_vca_id = None;
            c.master_muted = false;
            c.master_soloed = false;
            c.effective_fader_db = c.base_fader_db + c.trim_offset_db;
        }
        self.revision += 1;
        Ok(())
    }

    pub fn set_group_spill_lock(
        &mut self,
        group_id: &str,
        locked: bool,
    ) -> Result<(), VcaSpillError> {
        let g = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        g.spill_locked = locked;
        if locked && g.spill_state == SpillVisibilityState::Expanded {
            g.spill_state = SpillVisibilityState::Pinned;
        } else if !locked && g.spill_state == SpillVisibilityState::Pinned {
            g.spill_state = SpillVisibilityState::Expanded;
        }
        self.revision += 1;
        Ok(())
    }

    pub fn set_group_link_mode(
        &mut self,
        group_id: &str,
        mode: VcaLinkMode,
    ) -> Result<(), VcaSpillError> {
        let g = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        g.policy.link_mode = mode;
        self.recompute_group_members(group_id)?;
        self.revision += 1;
        Ok(())
    }

    pub fn set_channel_mute(&mut self, channel_id: &str, muted: bool) -> Result<(), VcaSpillError> {
        let parent = {
            let c = self.channels.get_mut(channel_id).ok_or_else(|| {
                VcaSpillError::UnknownMemberChannel {
                    channel_id: channel_id.to_owned(),
                }
            })?;
            c.muted = muted;
            c.parent_vca_id.clone()
        };
        if let Some(gid) = parent {
            self.recompute_group_members(&gid)?;
        }
        self.revision += 1;
        Ok(())
    }

    pub fn set_channel_solo(
        &mut self,
        channel_id: &str,
        soloed: bool,
    ) -> Result<(), VcaSpillError> {
        let parent = {
            let c = self.channels.get_mut(channel_id).ok_or_else(|| {
                VcaSpillError::UnknownMemberChannel {
                    channel_id: channel_id.to_owned(),
                }
            })?;
            c.soloed = soloed;
            c.parent_vca_id.clone()
        };
        if let Some(gid) = parent {
            self.recompute_group_members(&gid)?;
        }
        self.revision += 1;
        Ok(())
    }

    pub fn apply_operation(
        &mut self,
        group_id: &str,
        op: FaderLinkOperation,
    ) -> Result<FaderLinkSnapshot, VcaSpillError> {
        match op {
            FaderLinkOperation::MoveMasterDb { delta_db } => {
                if !delta_db.is_finite() {
                    return Err(VcaSpillError::InvalidNumericValue { field: "delta_db" });
                }
                let g = self.groups.get_mut(group_id).ok_or_else(|| {
                    VcaSpillError::UnknownVcaGroup {
                        group_id: group_id.to_owned(),
                    }
                })?;
                g.master_fader_db = clamp_db(
                    g.master_fader_db + delta_db,
                    g.policy.min_db,
                    g.policy.max_db,
                );
                self.recompute_group_members(group_id)?;
            }
            FaderLinkOperation::SetMasterDb { target_db } => {
                if !target_db.is_finite() {
                    return Err(VcaSpillError::InvalidNumericValue { field: "target_db" });
                }
                let g = self.groups.get_mut(group_id).ok_or_else(|| {
                    VcaSpillError::UnknownVcaGroup {
                        group_id: group_id.to_owned(),
                    }
                })?;
                if target_db < g.policy.min_db || target_db > g.policy.max_db {
                    return Err(VcaSpillError::InvalidGainRange {
                        value_db: target_db,
                        min_db: g.policy.min_db,
                        max_db: g.policy.max_db,
                    });
                }
                g.master_fader_db = target_db;
                self.recompute_group_members(group_id)?;
            }
            FaderLinkOperation::SetMemberTrimDb {
                channel_id,
                trim_db,
            } => {
                if !trim_db.is_finite() {
                    return Err(VcaSpillError::InvalidNumericValue { field: "trim_db" });
                }
                let limit_db = {
                    let g = self.groups.get(group_id).ok_or_else(|| {
                        VcaSpillError::UnknownVcaGroup {
                            group_id: group_id.to_owned(),
                        }
                    })?;
                    if !g.member_ids.contains(&channel_id) {
                        return Err(VcaSpillError::UnknownMemberChannel { channel_id });
                    }
                    g.policy.max_trim_db
                };
                if trim_db.abs() > limit_db {
                    return Err(VcaSpillError::InvalidTrimOffset {
                        value_db: trim_db,
                        limit_db,
                    });
                }
                if let Some(c) = self.channels.get_mut(&channel_id) {
                    c.trim_offset_db = trim_db;
                }
                self.recompute_group_members(group_id)?;
            }
            FaderLinkOperation::SetMasterMute { muted } => {
                let g = self.groups.get_mut(group_id).ok_or_else(|| {
                    VcaSpillError::UnknownVcaGroup {
                        group_id: group_id.to_owned(),
                    }
                })?;
                g.master_muted = muted;
                self.recompute_group_members(group_id)?;
            }
            FaderLinkOperation::SetMasterSolo { soloed } => {
                let g = self.groups.get_mut(group_id).ok_or_else(|| {
                    VcaSpillError::UnknownVcaGroup {
                        group_id: group_id.to_owned(),
                    }
                })?;
                g.master_soloed = soloed;
                self.recompute_group_members(group_id)?;
            }
            FaderLinkOperation::ToggleSpill { include_nested } => {
                let state = self
                    .groups
                    .get(group_id)
                    .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                        group_id: group_id.to_owned(),
                    })?
                    .spill_state;
                if state == SpillVisibilityState::Collapsed {
                    let _ = self.expand_spill(group_id, include_nested)?;
                } else {
                    self.collapse_group(group_id)?;
                }
            }
            FaderLinkOperation::CollapseAll => {
                self.collapse_all_spills();
            }
        }
        self.revision += 1;
        self.snapshot_group(group_id)
    }

    pub fn expand_spill(
        &mut self,
        group_id: &str,
        include_nested: bool,
    ) -> Result<SpillFrame, VcaSpillError> {
        let (locked, max_depth) = {
            let g = self
                .groups
                .get(group_id)
                .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                    group_id: group_id.to_owned(),
                })?;
            (g.spill_locked, g.policy.max_spill_depth)
        };
        let depth = self.group_depth(group_id)?;
        if depth > max_depth {
            return Err(VcaSpillError::NestedSpillDepthExceeded { max_depth });
        }

        let mut expanded_groups = BTreeSet::new();
        expanded_groups.insert(group_id.to_owned());
        if include_nested {
            let mut queue = vec![group_id.to_owned()];
            while let Some(current) = queue.pop() {
                for (gid, spec) in &self.groups {
                    if spec.parent_group_id.as_deref() == Some(current.as_str())
                        && expanded_groups.insert(gid.clone())
                    {
                        let child_depth = self.group_depth(gid)?;
                        if child_depth > max_depth {
                            return Err(VcaSpillError::NestedSpillDepthExceeded { max_depth });
                        }
                        queue.push(gid.clone());
                    }
                }
            }
        }

        for gid in &expanded_groups {
            if let Some(g) = self.groups.get_mut(gid) {
                if !locked || gid == group_id {
                    g.spill_state = if g.spill_locked {
                        SpillVisibilityState::Pinned
                    } else {
                        SpillVisibilityState::Expanded
                    };
                }
            }
        }

        if !self.spill_stack.iter().any(|id| id == group_id) {
            self.spill_stack.push(group_id.to_owned());
        }

        let mut expanded_member_ids = Vec::new();
        let mut hidden_channel_ids = Vec::new();
        for (cid, strip) in &self.channels {
            let in_expanded = strip
                .parent_vca_id
                .as_ref()
                .map(|pid| expanded_groups.contains(pid))
                .unwrap_or(false);
            if in_expanded {
                expanded_member_ids.push(cid.clone());
            } else if strip.role != ChannelRole::VcaMaster {
                hidden_channel_ids.push(cid.clone());
            }
        }
        self.revision += 1;
        Ok(SpillFrame {
            group_id: group_id.to_owned(),
            depth,
            expanded_member_ids,
            hidden_channel_ids,
        })
    }

    pub fn collapse_group(&mut self, group_id: &str) -> Result<(), VcaSpillError> {
        let g = self
            .groups
            .get_mut(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        if g.spill_locked {
            return Err(VcaSpillError::SpillLocked {
                group_id: group_id.to_owned(),
            });
        }
        g.spill_state = SpillVisibilityState::Collapsed;
        self.spill_stack.retain(|id| id != group_id);
        self.revision += 1;
        Ok(())
    }

    pub fn collapse_spill_top(&mut self) -> Result<String, VcaSpillError> {
        let top = self
            .spill_stack
            .last()
            .cloned()
            .ok_or(VcaSpillError::EmptySpillStack)?;
        self.collapse_group(&top)?;
        Ok(top)
    }

    pub fn collapse_all_spills(&mut self) {
        let mut kept = Vec::new();
        for (gid, g) in &mut self.groups {
            if g.spill_locked {
                if g.spill_state != SpillVisibilityState::Collapsed {
                    kept.push(gid.clone());
                }
            } else {
                g.spill_state = SpillVisibilityState::Collapsed;
            }
        }
        self.spill_stack = kept;
        self.revision += 1;
    }

    pub fn visible_channels(&self) -> Vec<String> {
        let expanded_groups: BTreeSet<&str> = self
            .groups
            .iter()
            .filter(|(_, g)| g.spill_state != SpillVisibilityState::Collapsed)
            .map(|(gid, _)| gid.as_str())
            .collect();
        if expanded_groups.is_empty() {
            return self.channels.keys().cloned().collect();
        }
        let mut result = Vec::new();
        for (cid, strip) in &self.channels {
            let is_member_of_expanded = strip
                .parent_vca_id
                .as_deref()
                .map(|gid| expanded_groups.contains(gid))
                .unwrap_or(false);
            if strip.role == ChannelRole::VcaMaster || is_member_of_expanded {
                result.push(cid.clone());
            }
        }
        result
    }

    pub fn snapshot_group(&self, group_id: &str) -> Result<FaderLinkSnapshot, VcaSpillError> {
        let g = self
            .groups
            .get(group_id)
            .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                group_id: group_id.to_owned(),
            })?;
        let mut effective_members = BTreeMap::new();
        let mut effective_mutes = BTreeMap::new();
        let mut effective_solos = BTreeMap::new();
        for cid in &g.member_ids {
            if let Some(c) = self.channels.get(cid) {
                effective_members.insert(cid.clone(), c.effective_fader_db);
                effective_mutes.insert(cid.clone(), c.master_muted || c.muted);
                effective_solos.insert(cid.clone(), c.master_soloed || c.soloed);
            }
        }
        Ok(FaderLinkSnapshot {
            group_id: g.group_id.clone(),
            master_fader_db: g.master_fader_db,
            master_muted: g.master_muted,
            master_soloed: g.master_soloed,
            spill_state: g.spill_state,
            effective_members,
            effective_mutes,
            effective_solos,
        })
    }

    pub fn validate_invariants(&self) -> Result<(), VcaSpillError> {
        for gid in self.groups.keys() {
            let _ = self.group_depth(gid)?;
        }
        for (gid, g) in &self.groups {
            g.policy.validate()?;
            if g.member_ids.len() > g.policy.max_members_per_group {
                return Err(VcaSpillError::GroupMemberLimitExceeded {
                    group_id: gid.clone(),
                    limit: g.policy.max_members_per_group,
                });
            }
            for cid in &g.member_ids {
                let c =
                    self.channels
                        .get(cid)
                        .ok_or_else(|| VcaSpillError::UnknownMemberChannel {
                            channel_id: cid.clone(),
                        })?;
                if c.parent_vca_id.as_deref() != Some(gid.as_str()) {
                    return Err(VcaSpillError::LinkConflict {
                        channel_id: cid.clone(),
                        reason: "编组成员索引与通道归属不一致".to_owned(),
                    });
                }
            }
        }
        for (cid, c) in &self.channels {
            if let Some(gid) = &c.parent_vca_id {
                let g = self
                    .groups
                    .get(gid)
                    .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                        group_id: gid.clone(),
                    })?;
                if !g.member_ids.contains(cid) {
                    return Err(VcaSpillError::LinkConflict {
                        channel_id: cid.clone(),
                        reason: "通道归属指向了不包含该通道的编组".to_owned(),
                    });
                }
            }
        }
        Ok(())
    }

    fn group_depth(&self, group_id: &str) -> Result<usize, VcaSpillError> {
        let mut visited = BTreeSet::new();
        let mut current = group_id;
        let mut depth = 1usize;
        loop {
            if !visited.insert(current) {
                return Err(VcaSpillError::CycleDetected {
                    group_id: current.to_owned(),
                });
            }
            let g = self
                .groups
                .get(current)
                .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                    group_id: current.to_owned(),
                })?;
            match g.parent_group_id.as_deref() {
                Some(pid) => {
                    depth += 1;
                    current = pid;
                }
                None => return Ok(depth),
            }
        }
    }

    fn recompute_group_members(&mut self, group_id: &str) -> Result<(), VcaSpillError> {
        let (
            mode,
            mute_policy,
            solo_policy,
            master_db,
            master_muted,
            master_soloed,
            min_db,
            max_db,
            members,
        ) = {
            let g = self
                .groups
                .get(group_id)
                .ok_or_else(|| VcaSpillError::UnknownVcaGroup {
                    group_id: group_id.to_owned(),
                })?;
            (
                g.policy.link_mode,
                g.policy.mute_policy,
                g.policy.solo_policy,
                g.master_fader_db,
                g.master_muted,
                g.master_soloed,
                g.policy.min_db,
                g.policy.max_db,
                g.member_ids.clone(),
            )
        };
        for cid in members {
            if let Some(c) = self.channels.get_mut(&cid) {
                c.effective_fader_db = compute_effective_fader(
                    mode,
                    c.base_fader_db,
                    c.trim_offset_db,
                    master_db,
                    min_db,
                    max_db,
                );
                c.master_muted =
                    compute_effective_mute(mute_policy, c.muted, c.soloed, master_muted);
                c.master_soloed = compute_effective_solo(solo_policy, c.soloed, master_soloed);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
