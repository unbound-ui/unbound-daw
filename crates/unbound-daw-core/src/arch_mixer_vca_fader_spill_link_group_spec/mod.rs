use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIN_GAIN_DB: f64 = -144.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_NESTING_DEPTH: usize = 8;
const DEFAULT_EPSILON_DB: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpillMode {
    Collapsed,
    Expanded,
    ExclusiveSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LinkFlags {
    pub volume: bool,
    pub mute: bool,
    pub solo: bool,
    pub pan: bool,
    pub record_arm: bool,
}

impl LinkFlags {
    pub fn volume_and_mute() -> Self {
        Self {
            volume: true,
            mute: true,
            solo: false,
            pan: false,
            record_arm: false,
        }
    }

    pub fn full_console() -> Self {
        Self {
            volume: true,
            mute: true,
            solo: true,
            pan: true,
            record_arm: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationMergeMode {
    AdditiveDb,
    ReplaceWithVca,
    MultiplyLinear,
    ClampToUnity,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VcaError {
    EmptyGroupName,
    DuplicateGroup(VcaGroupId),
    GroupNotFound(VcaGroupId),
    ChannelNotFound(ChannelId),
    CycleDetected {
        group: VcaGroupId,
        target: VcaGroupId,
    },
    MaxNestingExceeded {
        max_depth: usize,
    },
    InvalidGainDb(f64),
    InvalidPan(f64),
    InvalidTimestamp {
        prev_tick: u64,
        next_tick: u64,
    },
    NonFiniteAutomationValue(f64),
    SelfMembership(VcaGroupId),
    AlreadyMember {
        group: VcaGroupId,
        channel: ChannelId,
    },
    MemberNotFound {
        group: VcaGroupId,
        channel: ChannelId,
    },
    EmptyAutomationMerge,
    InvalidLinearGain(f64),
}

impl fmt::Display for VcaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGroupName => write!(f, "VCA 联动组名称不能为空"),
            Self::DuplicateGroup(id) => write!(f, "VCA 联动组已存在: {}", id.0),
            Self::GroupNotFound(id) => write!(f, "未找到 VCA 联动组: {}", id.0),
            Self::ChannelNotFound(id) => write!(f, "未找到通道: {}", id.0),
            Self::CycleDetected { group, target } => {
                write!(
                    f,
                    "检测到 VCA 嵌套循环引用: 组 {} -> 组 {}",
                    group.0, target.0
                )
            }
            Self::MaxNestingExceeded { max_depth } => {
                write!(f, "VCA 嵌套深度超出上限: {}", max_depth)
            }
            Self::InvalidGainDb(val) => write!(f, "无效的增益分贝值: {}", val),
            Self::InvalidPan(val) => write!(f, "无效的声像位置值: {}", val),
            Self::InvalidTimestamp {
                prev_tick,
                next_tick,
            } => {
                write!(f, "自动化关键点时间戳逆序: {} > {}", prev_tick, next_tick)
            }
            Self::NonFiniteAutomationValue(val) => write!(f, "自动化关键点数值非有限数: {}", val),
            Self::SelfMembership(id) => write!(f, "VCA 联动组不能将自身作为子组: {}", id.0),
            Self::AlreadyMember { group, channel } => {
                write!(f, "通道 {} 已属于 VCA 联动组 {}", channel.0, group.0)
            }
            Self::MemberNotFound { group, channel } => {
                write!(f, "通道 {} 不属于 VCA 联动组 {}", channel.0, group.0)
            }
            Self::EmptyAutomationMerge => write!(f, "自动化合并输入为空"),
            Self::InvalidLinearGain(val) => write!(f, "无效的线性增益值: {}", val),
        }
    }
}

impl Error for VcaError {}

pub fn clamp_gain_db(db: f64) -> Result<f64, VcaError> {
    if !db.is_finite() {
        return Err(VcaError::InvalidGainDb(db));
    }
    Ok(db.clamp(MIN_GAIN_DB, MAX_GAIN_DB))
}

pub fn clamp_pan(pan: f64) -> Result<f64, VcaError> {
    if !pan.is_finite() {
        return Err(VcaError::InvalidPan(pan));
    }
    Ok(pan.clamp(-1.0, 1.0))
}

pub fn db_to_linear(db: f64) -> Result<f64, VcaError> {
    if !db.is_finite() {
        return Err(VcaError::InvalidGainDb(db));
    }
    if db <= MIN_GAIN_DB {
        return Ok(0.0);
    }
    Ok(10.0_f64.powf(db / 20.0))
}

pub fn linear_to_db(linear: f64) -> Result<f64, VcaError> {
    if !linear.is_finite() || linear < 0.0 {
        return Err(VcaError::InvalidLinearGain(linear));
    }
    if linear <= 0.0 {
        return Ok(MIN_GAIN_DB);
    }
    let db = 20.0 * linear.log10();
    Ok(db.clamp(MIN_GAIN_DB, MAX_GAIN_DB))
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaFaderState {
    pub gain_db: f64,
    pub muted: bool,
    pub soloed: bool,
    pub pan: f64,
    pub record_armed: bool,
    pub bypassed: bool,
}

impl VcaFaderState {
    pub fn unity() -> Self {
        Self {
            gain_db: 0.0,
            muted: false,
            soloed: false,
            pan: 0.0,
            record_armed: false,
            bypassed: false,
        }
    }

    pub fn with_gain_db(gain_db: f64) -> Result<Self, VcaError> {
        let clamped = clamp_gain_db(gain_db)?;
        Ok(Self {
            gain_db: clamped,
            muted: false,
            soloed: false,
            pan: 0.0,
            record_armed: false,
            bypassed: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VcaGroup {
    pub id: VcaGroupId,
    pub name: String,
    pub state: VcaFaderState,
    pub link_flags: LinkFlags,
    pub spill_mode: SpillMode,
    pub member_channels: BTreeSet<ChannelId>,
    pub child_groups: BTreeSet<VcaGroupId>,
    pub sort_order: u32,
}

impl VcaGroup {
    pub fn new(
        id: VcaGroupId,
        name: String,
        link_flags: LinkFlags,
        sort_order: u32,
    ) -> Result<Self, VcaError> {
        if name.trim().is_empty() {
            return Err(VcaError::EmptyGroupName);
        }
        Ok(Self {
            id,
            name,
            state: VcaFaderState::unity(),
            link_flags,
            spill_mode: SpillMode::Collapsed,
            member_channels: BTreeSet::new(),
            child_groups: BTreeSet::new(),
            sort_order,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveChannelState {
    pub channel_id: ChannelId,
    pub base_gain_db: f64,
    pub vca_offset_db: f64,
    pub total_gain_db: f64,
    pub effective_linear: f64,
    pub effective_muted: bool,
    pub effective_soloed: bool,
    pub effective_pan: f64,
    pub effective_record_armed: bool,
    pub contributing_groups: Vec<VcaGroupId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpillEntry {
    VcaHeader {
        group_id: VcaGroupId,
        depth: usize,
        expanded: bool,
    },
    ChannelStrip {
        channel_id: ChannelId,
        owner_group: Option<VcaGroupId>,
        depth: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillSnapshot {
    pub entries: Vec<SpillEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn new(points: Vec<AutomationPoint>) -> Result<Self, VcaError> {
        let mut prev_tick: Option<u64> = None;
        for pt in &points {
            if !pt.value_db.is_finite() {
                return Err(VcaError::NonFiniteAutomationValue(pt.value_db));
            }
            if let Some(prev) = prev_tick
                && pt.tick < prev
            {
                return Err(VcaError::InvalidTimestamp {
                    prev_tick: prev,
                    next_tick: pt.tick,
                });
            }
            prev_tick = Some(pt.tick);
        }
        let mut normalized: Vec<AutomationPoint> = Vec::with_capacity(points.len());
        for pt in points {
            let clamped = pt.value_db.clamp(MIN_GAIN_DB, MAX_GAIN_DB);
            if let Some(last) = normalized.last_mut()
                && last.tick == pt.tick
            {
                last.value_db = clamped;
                continue;
            }
            normalized.push(AutomationPoint {
                tick: pt.tick,
                value_db: clamped,
            });
        }
        Ok(Self { points: normalized })
    }

    pub fn points(&self) -> &[AutomationPoint] {
        &self.points
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn sample_at(&self, tick: u64) -> f64 {
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        if tick <= first.tick {
            return first.value_db;
        }
        let Some(last) = self.points.last() else {
            return 0.0;
        };
        if tick >= last.tick {
            return last.value_db;
        }
        let mut idx = 0usize;
        while idx + 1 < self.points.len() {
            let left = self.points[idx];
            let right = self.points[idx + 1];
            if tick >= left.tick && tick <= right.tick {
                let span = (right.tick - left.tick) as f64;
                if span <= 0.0 {
                    return right.value_db;
                }
                let ratio = (tick - left.tick) as f64 / span;
                return left.value_db + (right.value_db - left.value_db) * ratio;
            }
            idx += 1;
        }
        last.value_db
    }

    pub fn coalesce(&mut self, epsilon_db: f64) {
        if self.points.len() <= 2 {
            return;
        }
        let tol = if epsilon_db.is_finite() && epsilon_db >= 0.0 {
            epsilon_db
        } else {
            DEFAULT_EPSILON_DB
        };
        let mut kept = Vec::with_capacity(self.points.len());
        kept.push(self.points[0]);
        for idx in 1..(self.points.len() - 1) {
            let prev = match kept.last() {
                Some(p) => *p,
                None => continue,
            };
            let curr = self.points[idx];
            let next = self.points[idx + 1];
            let span = (next.tick - prev.tick) as f64;
            let expected = if span > 0.0 {
                let ratio = (curr.tick - prev.tick) as f64 / span;
                prev.value_db + (next.value_db - prev.value_db) * ratio
            } else {
                prev.value_db
            };
            if (curr.value_db - expected).abs() > tol {
                kept.push(curr);
            }
        }
        if let Some(last) = self.points.last() {
            kept.push(*last);
        }
        self.points = kept;
    }
}

pub fn merge_automation(
    channel_lane: &AutomationLane,
    vca_lanes: &[&AutomationLane],
    mode: AutomationMergeMode,
) -> Result<AutomationLane, VcaError> {
    if channel_lane.is_empty() && vca_lanes.iter().all(|lane| lane.is_empty()) {
        return Err(VcaError::EmptyAutomationMerge);
    }
    let mut ticks = BTreeSet::new();
    for pt in channel_lane.points() {
        ticks.insert(pt.tick);
    }
    for lane in vca_lanes {
        for pt in lane.points() {
            ticks.insert(pt.tick);
        }
    }
    let mut merged = Vec::with_capacity(ticks.len());
    for tick in ticks {
        let base_db = channel_lane.sample_at(tick);
        let value_db = match mode {
            AutomationMergeMode::AdditiveDb => {
                let mut sum = base_db;
                for lane in vca_lanes {
                    sum += lane.sample_at(tick);
                }
                clamp_gain_db(sum)?
            }
            AutomationMergeMode::ReplaceWithVca => {
                if let Some(last_vca) = vca_lanes.last() {
                    clamp_gain_db(last_vca.sample_at(tick))?
                } else {
                    clamp_gain_db(base_db)?
                }
            }
            AutomationMergeMode::MultiplyLinear => {
                let mut linear = db_to_linear(base_db)?;
                for lane in vca_lanes {
                    linear *= db_to_linear(lane.sample_at(tick))?;
                }
                linear_to_db(linear)?
            }
            AutomationMergeMode::ClampToUnity => {
                let mut sum = base_db;
                for lane in vca_lanes {
                    sum += lane.sample_at(tick);
                }
                clamp_gain_db(sum)?.min(0.0)
            }
        };
        merged.push(AutomationPoint { tick, value_db });
    }
    let mut lane = AutomationLane::new(merged)?;
    lane.coalesce(DEFAULT_EPSILON_DB);
    Ok(lane)
}

#[derive(Debug, Clone, Default)]
pub struct VcaMixerEngine {
    channels: BTreeMap<ChannelId, VcaFaderState>,
    groups: BTreeMap<VcaGroupId, VcaGroup>,
    channel_automation: BTreeMap<ChannelId, AutomationLane>,
    group_automation: BTreeMap<VcaGroupId, AutomationLane>,
}

impl VcaMixerEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_channel(
        &mut self,
        channel_id: ChannelId,
        state: VcaFaderState,
    ) -> Result<(), VcaError> {
        let gain_db = clamp_gain_db(state.gain_db)?;
        let pan = clamp_pan(state.pan)?;
        self.channels.insert(
            channel_id,
            VcaFaderState {
                gain_db,
                muted: state.muted,
                soloed: state.soloed,
                pan,
                record_armed: state.record_armed,
                bypassed: state.bypassed,
            },
        );
        Ok(())
    }

    pub fn update_channel_state(
        &mut self,
        channel_id: ChannelId,
        state: VcaFaderState,
    ) -> Result<(), VcaError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(VcaError::ChannelNotFound(channel_id));
        }
        self.register_channel(channel_id, state)
    }

    pub fn create_group(&mut self, group: VcaGroup) -> Result<(), VcaError> {
        if self.groups.contains_key(&group.id) {
            return Err(VcaError::DuplicateGroup(group.id));
        }
        self.groups.insert(group.id, group);
        Ok(())
    }

    pub fn group(&self, group_id: VcaGroupId) -> Option<&VcaGroup> {
        self.groups.get(&group_id)
    }

    pub fn set_group_state(
        &mut self,
        group_id: VcaGroupId,
        state: VcaFaderState,
    ) -> Result<(), VcaError> {
        let gain_db = clamp_gain_db(state.gain_db)?;
        let pan = clamp_pan(state.pan)?;
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound(group_id))?;
        group.state = VcaFaderState {
            gain_db,
            muted: state.muted,
            soloed: state.soloed,
            pan,
            record_armed: state.record_armed,
            bypassed: state.bypassed,
        };
        Ok(())
    }

    pub fn apply_group_delta_db(
        &mut self,
        group_id: VcaGroupId,
        delta_db: f64,
    ) -> Result<f64, VcaError> {
        if !delta_db.is_finite() {
            return Err(VcaError::InvalidGainDb(delta_db));
        }
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound(group_id))?;
        let next = clamp_gain_db(group.state.gain_db + delta_db)?;
        group.state.gain_db = next;
        Ok(next)
    }

    pub fn add_channel_member(
        &mut self,
        group_id: VcaGroupId,
        channel_id: ChannelId,
    ) -> Result<(), VcaError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(VcaError::ChannelNotFound(channel_id));
        }
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound(group_id))?;
        if !group.member_channels.insert(channel_id) {
            return Err(VcaError::AlreadyMember {
                group: group_id,
                channel: channel_id,
            });
        }
        Ok(())
    }

    pub fn remove_channel_member(
        &mut self,
        group_id: VcaGroupId,
        channel_id: ChannelId,
    ) -> Result<(), VcaError> {
        let group = self
            .groups
            .get_mut(&group_id)
            .ok_or(VcaError::GroupNotFound(group_id))?;
        if !group.member_channels.remove(&channel_id) {
            return Err(VcaError::MemberNotFound {
                group: group_id,
                channel: channel_id,
            });
        }
        Ok(())
    }

    pub fn attach_child_group(
        &mut self,
        parent_id: VcaGroupId,
        child_id: VcaGroupId,
    ) -> Result<(), VcaError> {
        if parent_id == child_id {
            return Err(VcaError::SelfMembership(parent_id));
        }
        if !self.groups.contains_key(&parent_id) {
            return Err(VcaError::GroupNotFound(parent_id));
        }
        if !self.groups.contains_key(&child_id) {
            return Err(VcaError::GroupNotFound(child_id));
        }
        if self.can_reach_group(child_id, parent_id) {
            return Err(VcaError::CycleDetected {
                group: parent_id,
                target: child_id,
            });
        }
        let projected_depth = self.ancestor_depth(parent_id) + 1 + self.subtree_height(child_id);
        if projected_depth > MAX_NESTING_DEPTH {
            return Err(VcaError::MaxNestingExceeded {
                max_depth: MAX_NESTING_DEPTH,
            });
        }
        if let Some(parent) = self.groups.get_mut(&parent_id) {
            parent.child_groups.insert(child_id);
        }
        Ok(())
    }

    pub fn detach_child_group(
        &mut self,
        parent_id: VcaGroupId,
        child_id: VcaGroupId,
    ) -> Result<(), VcaError> {
        let parent = self
            .groups
            .get_mut(&parent_id)
            .ok_or(VcaError::GroupNotFound(parent_id))?;
        parent.child_groups.remove(&child_id);
        Ok(())
    }

    pub fn set_spill_mode(
        &mut self,
        group_id: VcaGroupId,
        mode: SpillMode,
    ) -> Result<(), VcaError> {
        if !self.groups.contains_key(&group_id) {
            return Err(VcaError::GroupNotFound(group_id));
        }
        if mode == SpillMode::ExclusiveSolo {
            for group in self.groups.values_mut() {
                if group.id == group_id {
                    group.spill_mode = SpillMode::ExclusiveSolo;
                } else {
                    group.spill_mode = SpillMode::Collapsed;
                }
            }
        } else if let Some(group) = self.groups.get_mut(&group_id) {
            group.spill_mode = mode;
        }
        Ok(())
    }

    pub fn set_channel_automation(
        &mut self,
        channel_id: ChannelId,
        lane: AutomationLane,
    ) -> Result<(), VcaError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(VcaError::ChannelNotFound(channel_id));
        }
        self.channel_automation.insert(channel_id, lane);
        Ok(())
    }

    pub fn set_group_automation(
        &mut self,
        group_id: VcaGroupId,
        lane: AutomationLane,
    ) -> Result<(), VcaError> {
        if !self.groups.contains_key(&group_id) {
            return Err(VcaError::GroupNotFound(group_id));
        }
        self.group_automation.insert(group_id, lane);
        Ok(())
    }

    pub fn controlling_groups_for_channel(&self, channel_id: ChannelId) -> Vec<VcaGroupId> {
        let mut active = BTreeSet::new();
        for group in self.groups.values() {
            if group.member_channels.contains(&channel_id) {
                active.insert(group.id);
                self.collect_ancestors(group.id, &mut active);
            }
        }
        active.into_iter().collect()
    }

    pub fn effective_channel_state(
        &self,
        channel_id: ChannelId,
    ) -> Result<EffectiveChannelState, VcaError> {
        let base = self
            .channels
            .get(&channel_id)
            .ok_or(VcaError::ChannelNotFound(channel_id))?;
        let controllers = self.controlling_groups_for_channel(channel_id);
        let mut vca_offset_db = 0.0;
        let mut effective_muted = base.muted;
        let mut effective_soloed = base.soloed;
        let mut effective_pan = base.pan;
        let mut effective_record_armed = base.record_armed;
        let mut contributing_groups = Vec::new();
        for gid in controllers {
            if let Some(group) = self.groups.get(&gid)
                && !group.state.bypassed
            {
                contributing_groups.push(gid);
                if group.link_flags.volume {
                    vca_offset_db += group.state.gain_db;
                }
                if group.link_flags.mute && group.state.muted {
                    effective_muted = true;
                }
                if group.link_flags.solo && group.state.soloed {
                    effective_soloed = true;
                }
                if group.link_flags.pan {
                    effective_pan = (effective_pan + group.state.pan).clamp(-1.0, 1.0);
                }
                if group.link_flags.record_arm && group.state.record_armed {
                    effective_record_armed = true;
                }
            }
        }
        let total_gain_db = clamp_gain_db(base.gain_db + vca_offset_db)?;
        let effective_linear = if effective_muted {
            0.0
        } else {
            db_to_linear(total_gain_db)?
        };
        Ok(EffectiveChannelState {
            channel_id,
            base_gain_db: base.gain_db,
            vca_offset_db,
            total_gain_db,
            effective_linear,
            effective_muted,
            effective_soloed,
            effective_pan,
            effective_record_armed,
            contributing_groups,
        })
    }

    pub fn all_effective_states(&self) -> Result<Vec<EffectiveChannelState>, VcaError> {
        let mut out = Vec::with_capacity(self.channels.len());
        for &cid in self.channels.keys() {
            out.push(self.effective_channel_state(cid)?);
        }
        Ok(out)
    }

    pub fn coalesce_group_into_members(&mut self, group_id: VcaGroupId) -> Result<usize, VcaError> {
        let group = self
            .groups
            .get(&group_id)
            .ok_or(VcaError::GroupNotFound(group_id))?
            .clone();
        if group.state.bypassed || !group.link_flags.volume {
            return Ok(0);
        }
        let mut affected = 0usize;
        for cid in self.descendant_member_channels(group_id) {
            if let Some(ch) = self.channels.get_mut(&cid) {
                ch.gain_db = clamp_gain_db(ch.gain_db + group.state.gain_db)?;
                affected += 1;
            }
        }
        if let Some(g) = self.groups.get_mut(&group_id) {
            g.state.gain_db = 0.0;
        }
        Ok(affected)
    }

    pub fn merge_channel_automation(
        &self,
        channel_id: ChannelId,
        mode: AutomationMergeMode,
    ) -> Result<AutomationLane, VcaError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(VcaError::ChannelNotFound(channel_id));
        }
        let empty = AutomationLane::new(Vec::new())?;
        let base_lane = self.channel_automation.get(&channel_id).unwrap_or(&empty);
        let mut vca_lanes = Vec::new();
        for gid in self.controlling_groups_for_channel(channel_id) {
            if let Some(group) = self.groups.get(&gid)
                && !group.state.bypassed
                && group.link_flags.volume
                && let Some(lane) = self.group_automation.get(&gid)
            {
                vca_lanes.push(lane);
            }
        }
        merge_automation(base_lane, &vca_lanes, mode)
    }

    pub fn spill_snapshot(&self, base_order: &[ChannelId]) -> SpillSnapshot {
        let mut child_ids = BTreeSet::new();
        for group in self.groups.values() {
            for &cid in &group.child_groups {
                child_ids.insert(cid);
            }
        }
        let mut root_groups: Vec<&VcaGroup> = self
            .groups
            .values()
            .filter(|g| !child_ids.contains(&g.id))
            .collect();
        root_groups.sort_by_key(|g| (g.sort_order, g.id));

        let mut entries = Vec::new();
        let mut emitted_channels = BTreeSet::new();
        for group in root_groups {
            self.emit_group_spill(group.id, 0, &mut entries, &mut emitted_channels);
        }
        for &cid in base_order {
            if self.channels.contains_key(&cid) && !emitted_channels.contains(&cid) {
                entries.push(SpillEntry::ChannelStrip {
                    channel_id: cid,
                    owner_group: None,
                    depth: 0,
                });
                emitted_channels.insert(cid);
            }
        }
        SpillSnapshot { entries }
    }

    fn emit_group_spill(
        &self,
        group_id: VcaGroupId,
        depth: usize,
        entries: &mut Vec<SpillEntry>,
        emitted_channels: &mut BTreeSet<ChannelId>,
    ) {
        let Some(group) = self.groups.get(&group_id) else {
            return;
        };
        let expanded = group.spill_mode != SpillMode::Collapsed;
        entries.push(SpillEntry::VcaHeader {
            group_id,
            depth,
            expanded,
        });
        if !expanded {
            return;
        }
        let mut children: Vec<&VcaGroup> = group
            .child_groups
            .iter()
            .filter_map(|cid| self.groups.get(cid))
            .collect();
        children.sort_by_key(|g| (g.sort_order, g.id));
        for child in children {
            self.emit_group_spill(child.id, depth + 1, entries, emitted_channels);
        }
        for &cid in &group.member_channels {
            entries.push(SpillEntry::ChannelStrip {
                channel_id: cid,
                owner_group: Some(group_id),
                depth: depth + 1,
            });
            emitted_channels.insert(cid);
        }
    }

    fn can_reach_group(&self, start: VcaGroupId, target: VcaGroupId) -> bool {
        let mut stack = vec![start];
        let mut visited = BTreeSet::new();
        while let Some(curr) = stack.pop() {
            if curr == target {
                return true;
            }
            if !visited.insert(curr) {
                continue;
            }
            if let Some(group) = self.groups.get(&curr) {
                for &child in &group.child_groups {
                    stack.push(child);
                }
            }
        }
        false
    }

    fn collect_ancestors(&self, child: VcaGroupId, out: &mut BTreeSet<VcaGroupId>) {
        let mut stack = vec![child];
        while let Some(curr) = stack.pop() {
            for group in self.groups.values() {
                if group.child_groups.contains(&curr) && out.insert(group.id) {
                    stack.push(group.id);
                }
            }
        }
    }

    fn ancestor_depth(&self, target: VcaGroupId) -> usize {
        let mut best = 0usize;
        for group in self.groups.values() {
            if group.child_groups.contains(&target) {
                let candidate = 1 + self.ancestor_depth(group.id);
                if candidate > best {
                    best = candidate;
                }
            }
        }
        best
    }

    fn subtree_height(&self, root: VcaGroupId) -> usize {
        let Some(group) = self.groups.get(&root) else {
            return 0;
        };
        let mut best = 0usize;
        for &child in &group.child_groups {
            let candidate = 1 + self.subtree_height(child);
            if candidate > best {
                best = candidate;
            }
        }
        best
    }

    fn descendant_member_channels(&self, root: VcaGroupId) -> BTreeSet<ChannelId> {
        let mut members = BTreeSet::new();
        let mut stack = vec![root];
        let mut visited = BTreeSet::new();
        while let Some(curr) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            if let Some(group) = self.groups.get(&curr) {
                for &cid in &group.member_channels {
                    members.insert(cid);
                }
                for &child in &group.child_groups {
                    stack.push(child);
                }
            }
        }
        members
    }
}

#[cfg(test)]
mod tests;
