use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_FADER_GAIN_DB: f64 = 12.0;
const MIN_FINITE_GAIN_DB: f64 = -144.0;
const DEFAULT_UNITY_DB: f64 = 0.0;
const MAX_TRIM_OFFSET_DB: f64 = 24.0;
const MIN_TRIM_OFFSET_DB: f64 = -24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SendId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainDb(f64);

impl GainDb {
    pub fn unity() -> Self {
        Self(DEFAULT_UNITY_DB)
    }

    pub fn neg_inf() -> Self {
        Self(f64::NEG_INFINITY)
    }

    pub fn from_db(db: f64) -> Result<Self, VcaSpecError> {
        if db.is_nan() || db == f64::INFINITY {
            return Err(VcaSpecError::InvalidGainValue { value: db });
        }
        Ok(Self::clamped(db))
    }

    pub fn clamped(db: f64) -> Self {
        if db == f64::NEG_INFINITY || db < MIN_FINITE_GAIN_DB {
            Self(f64::NEG_INFINITY)
        } else if db > MAX_FADER_GAIN_DB {
            Self(MAX_FADER_GAIN_DB)
        } else {
            Self(db)
        }
    }

    pub fn is_silent(&self) -> bool {
        self.0 == f64::NEG_INFINITY
    }

    pub fn as_db(&self) -> f64 {
        self.0
    }

    pub fn to_linear(&self) -> f64 {
        if self.is_silent() {
            0.0
        } else {
            10.0_f64.powf(self.0 / 20.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelKind {
    AudioTrack,
    VcaMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SendSlot {
    pub id: SendId,
    pub tap_point: SendTapPoint,
    pub level_db: GainDb,
    pub muted: bool,
    pub follow_vca_mute: bool,
}

impl SendSlot {
    pub fn new(id: SendId, tap_point: SendTapPoint, level_db: GainDb) -> Self {
        let follow_vca_mute = matches!(tap_point, SendTapPoint::PostFader);
        Self {
            id,
            tap_point,
            level_db,
            muted: false,
            follow_vca_mute,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AutomationLane {
    points: BTreeMap<u64, GainDb>,
}

impl AutomationLane {
    pub fn new() -> Self {
        Self {
            points: BTreeMap::new(),
        }
    }

    pub fn set_point(&mut self, tick: u64, gain_db: GainDb) {
        self.points.insert(tick, gain_db);
    }

    pub fn sample_at(&self, tick: u64) -> Option<GainDb> {
        if self.points.is_empty() {
            return None;
        }
        if let Some(&exact) = self.points.get(&tick) {
            return Some(exact);
        }
        let prev = self.points.range(..=tick).next_back();
        let next = self.points.range(tick..).next();
        match (prev, next) {
            (Some((_, &g)), None) => Some(g),
            (None, Some((_, &g))) => Some(g),
            (Some((&t0, &g0)), Some((&t1, &g1))) => {
                if t0 == t1 {
                    return Some(g0);
                }
                if g0.is_silent() && g1.is_silent() {
                    return Some(GainDb::neg_inf());
                }
                let v0 = if g0.is_silent() {
                    MIN_FINITE_GAIN_DB
                } else {
                    g0.as_db()
                };
                let v1 = if g1.is_silent() {
                    MIN_FINITE_GAIN_DB
                } else {
                    g1.as_db()
                };
                let ratio = (tick - t0) as f64 / (t1 - t0) as f64;
                Some(GainDb::clamped(v0 + (v1 - v0) * ratio))
            }
            (None, None) => None,
        }
    }

    pub fn ticks(&self) -> BTreeSet<u64> {
        self.points.keys().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn clear(&mut self) {
        self.points.clear();
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MuteSoloState {
    pub muted: bool,
    pub soloed: bool,
    pub solo_safe: bool,
    pub independent_mute_override: bool,
    pub independent_solo_override: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrimState {
    pub offset_db: f64,
    pub enabled: bool,
}

impl Default for TrimState {
    fn default() -> Self {
        Self {
            offset_db: DEFAULT_UNITY_DB,
            enabled: true,
        }
    }
}

impl TrimState {
    pub fn effective_offset_db(&self) -> f64 {
        if self.enabled {
            self.offset_db
        } else {
            DEFAULT_UNITY_DB
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelNode {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub fader_db: GainDb,
    pub trim: TrimState,
    pub mute_solo: MuteSoloState,
    pub sends: BTreeMap<SendId, SendSlot>,
    pub automation: AutomationLane,
}

impl ChannelNode {
    pub fn fader_at(&self, tick: Option<u64>) -> GainDb {
        match tick {
            Some(t) => match self.automation.sample_at(t) {
                Some(sampled) => sampled,
                None => self.fader_db,
            },
            None => self.fader_db,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VcaSpillState {
    pub active_vca: Option<ChannelId>,
    pub include_nested_members: bool,
    pub visible_channels: Vec<ChannelId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveGainBreakdown {
    pub channel_id: ChannelId,
    pub base_fader_db: GainDb,
    pub ancestor_vca_contributions: BTreeMap<ChannelId, GainDb>,
    pub total_vca_offset_db: f64,
    pub trim_offset_db: f64,
    pub unclamped_db: f64,
    pub effective_db: GainDb,
    pub was_clamped_high: bool,
    pub was_clamped_silent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveSendLevel {
    pub send_id: SendId,
    pub tap_point: SendTapPoint,
    pub nominal_level_db: GainDb,
    pub vca_applied_offset_db: f64,
    pub effective_level_db: GainDb,
    pub effectively_muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveMuteSolo {
    pub channel_id: ChannelId,
    pub effectively_muted: bool,
    pub effectively_soloed: bool,
    pub muted_by_vca: bool,
    pub muted_by_other_solo: bool,
    pub soloed_by_vca: bool,
    pub override_applied: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoalescePolicy {
    pub detach_members_after_coalesce: bool,
    pub include_nested_vca_members: bool,
    pub absorb_trim_into_fader: bool,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            detach_members_after_coalesce: false,
            include_nested_vca_members: false,
            absorb_trim_into_fader: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceMemberReport {
    pub member_id: ChannelId,
    pub old_fader_db: GainDb,
    pub new_fader_db: GainDb,
    pub merged_automation_points: usize,
    pub clamped_points: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoalesceReport {
    pub vca_id: ChannelId,
    pub vca_previous_fader_db: GainDb,
    pub vca_previous_automation_points: usize,
    pub affected_members: Vec<CoalesceMemberReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VcaSpecError {
    InvalidGainValue {
        value: f64,
    },
    InvalidTrimOffset {
        value: f64,
    },
    ChannelAlreadyExists {
        id: ChannelId,
    },
    ChannelNotFound {
        id: ChannelId,
    },
    NotAVcaMaster {
        id: ChannelId,
    },
    SelfAttachmentForbidden {
        id: ChannelId,
    },
    CycleDetected {
        vca_id: ChannelId,
        member_id: ChannelId,
        path: Vec<ChannelId>,
    },
    SendAlreadyExists {
        channel_id: ChannelId,
        send_id: SendId,
    },
    SendNotFound {
        channel_id: ChannelId,
        send_id: SendId,
    },
    EmptyChannelName,
}

impl fmt::Display for VcaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGainValue { value } => {
                write!(f, "增益数值无效（{}），不能为非数字或正无穷", value)
            }
            Self::InvalidTrimOffset { value } => {
                write!(
                    f,
                    "相对微调偏移（{} dB）超出允许范围（-24 dB 至 +24 dB）",
                    value
                )
            }
            Self::ChannelAlreadyExists { id } => {
                write!(f, "通道 {} 已存在，无法重复注册", id.0)
            }
            Self::ChannelNotFound { id } => {
                write!(f, "未找到编号为 {} 的通道", id.0)
            }
            Self::NotAVcaMaster { id } => {
                write!(f, "通道 {} 不是主控编组轨，无法执行编组操作", id.0)
            }
            Self::SelfAttachmentForbidden { id } => {
                write!(f, "禁止将主控编组轨 {} 绑定为自身成员", id.0)
            }
            Self::CycleDetected {
                vca_id,
                member_id,
                path,
            } => {
                write!(
                    f,
                    "检测到编组嵌套环路，拒绝将成员 {} 挂载到主控 {}（路径长度 {}）",
                    member_id.0,
                    vca_id.0,
                    path.len()
                )
            }
            Self::SendAlreadyExists {
                channel_id,
                send_id,
            } => {
                write!(
                    f,
                    "通道 {} 的发送槽 {} 已存在，无法重复添加",
                    channel_id.0, send_id.0
                )
            }
            Self::SendNotFound {
                channel_id,
                send_id,
            } => {
                write!(f, "通道 {} 中未找到发送槽 {}", channel_id.0, send_id.0)
            }
            Self::EmptyChannelName => write!(f, "通道名称不能为空"),
        }
    }
}

impl Error for VcaSpecError {}

#[derive(Debug, Clone, Default)]
pub struct VcaGroupEngine {
    nodes: BTreeMap<ChannelId, ChannelNode>,
    vca_members: BTreeMap<ChannelId, BTreeSet<ChannelId>>,
    member_vcas: BTreeMap<ChannelId, BTreeSet<ChannelId>>,
    spill: VcaSpillState,
}

impl VcaGroupEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_channel(
        &mut self,
        id: ChannelId,
        name: impl Into<String>,
        kind: ChannelKind,
        fader_db: GainDb,
    ) -> Result<(), VcaSpecError> {
        let name_str = name.into();
        if name_str.trim().is_empty() {
            return Err(VcaSpecError::EmptyChannelName);
        }
        if self.nodes.contains_key(&id) {
            return Err(VcaSpecError::ChannelAlreadyExists { id });
        }
        let node = ChannelNode {
            id,
            name: name_str,
            kind,
            fader_db,
            trim: TrimState::default(),
            mute_solo: MuteSoloState::default(),
            sends: BTreeMap::new(),
            automation: AutomationLane::new(),
        };
        self.nodes.insert(id, node);
        if kind == ChannelKind::VcaMaster {
            self.vca_members.insert(id, BTreeSet::new());
        }
        self.member_vcas.insert(id, BTreeSet::new());
        Ok(())
    }

    pub fn channel(&self, id: ChannelId) -> Result<&ChannelNode, VcaSpecError> {
        match self.nodes.get(&id) {
            Some(node) => Ok(node),
            None => Err(VcaSpecError::ChannelNotFound { id }),
        }
    }

    pub fn set_fader_db(&mut self, id: ChannelId, fader_db: GainDb) -> Result<(), VcaSpecError> {
        match self.nodes.get_mut(&id) {
            Some(node) => {
                node.fader_db = fader_db;
                Ok(())
            }
            None => Err(VcaSpecError::ChannelNotFound { id }),
        }
    }

    pub fn set_trim(
        &mut self,
        id: ChannelId,
        offset_db: f64,
        enabled: bool,
    ) -> Result<(), VcaSpecError> {
        if !offset_db.is_finite() || !(MIN_TRIM_OFFSET_DB..=MAX_TRIM_OFFSET_DB).contains(&offset_db)
        {
            return Err(VcaSpecError::InvalidTrimOffset { value: offset_db });
        }
        match self.nodes.get_mut(&id) {
            Some(node) => {
                node.trim = TrimState { offset_db, enabled };
                Ok(())
            }
            None => Err(VcaSpecError::ChannelNotFound { id }),
        }
    }

    pub fn set_mute_solo(
        &mut self,
        id: ChannelId,
        state: MuteSoloState,
    ) -> Result<(), VcaSpecError> {
        match self.nodes.get_mut(&id) {
            Some(node) => {
                node.mute_solo = state;
                Ok(())
            }
            None => Err(VcaSpecError::ChannelNotFound { id }),
        }
    }

    pub fn add_send(&mut self, channel_id: ChannelId, slot: SendSlot) -> Result<(), VcaSpecError> {
        let node = match self.nodes.get_mut(&channel_id) {
            Some(n) => n,
            None => return Err(VcaSpecError::ChannelNotFound { id: channel_id }),
        };
        if node.sends.contains_key(&slot.id) {
            return Err(VcaSpecError::SendAlreadyExists {
                channel_id,
                send_id: slot.id,
            });
        }
        node.sends.insert(slot.id, slot);
        Ok(())
    }

    pub fn set_send_muted(
        &mut self,
        channel_id: ChannelId,
        send_id: SendId,
        muted: bool,
    ) -> Result<(), VcaSpecError> {
        let node = match self.nodes.get_mut(&channel_id) {
            Some(n) => n,
            None => return Err(VcaSpecError::ChannelNotFound { id: channel_id }),
        };
        match node.sends.get_mut(&send_id) {
            Some(slot) => {
                slot.muted = muted;
                Ok(())
            }
            None => Err(VcaSpecError::SendNotFound {
                channel_id,
                send_id,
            }),
        }
    }

    pub fn set_automation_point(
        &mut self,
        channel_id: ChannelId,
        tick: u64,
        gain_db: GainDb,
    ) -> Result<(), VcaSpecError> {
        let node = match self.nodes.get_mut(&channel_id) {
            Some(n) => n,
            None => return Err(VcaSpecError::ChannelNotFound { id: channel_id }),
        };
        node.automation.set_point(tick, gain_db);
        Ok(())
    }

    pub fn attach_member(
        &mut self,
        vca_id: ChannelId,
        member_id: ChannelId,
    ) -> Result<(), VcaSpecError> {
        let vca_node = self.channel(vca_id)?;
        if vca_node.kind != ChannelKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster { id: vca_id });
        }
        let _ = self.channel(member_id)?;
        if vca_id == member_id {
            return Err(VcaSpecError::SelfAttachmentForbidden { id: vca_id });
        }

        let mut visited = BTreeSet::new();
        let mut path = Vec::new();
        if self.dfs_find_path(member_id, vca_id, &mut visited, &mut path) {
            let mut cycle_path = Vec::with_capacity(path.len() + 1);
            cycle_path.push(vca_id);
            cycle_path.extend(path);
            return Err(VcaSpecError::CycleDetected {
                vca_id,
                member_id,
                path: cycle_path,
            });
        }

        self.vca_members
            .entry(vca_id)
            .or_default()
            .insert(member_id);
        self.member_vcas
            .entry(member_id)
            .or_default()
            .insert(vca_id);
        self.refresh_spill_if_active();
        Ok(())
    }

    pub fn detach_member(
        &mut self,
        vca_id: ChannelId,
        member_id: ChannelId,
    ) -> Result<bool, VcaSpecError> {
        let vca_node = self.channel(vca_id)?;
        if vca_node.kind != ChannelKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster { id: vca_id });
        }
        let _ = self.channel(member_id)?;
        let removed_child = match self.vca_members.get_mut(&vca_id) {
            Some(children) => children.remove(&member_id),
            None => false,
        };
        if let Some(parents) = self.member_vcas.get_mut(&member_id) {
            parents.remove(&vca_id);
        }
        self.refresh_spill_if_active();
        Ok(removed_child)
    }

    pub fn validate_acyclic(&self) -> Result<(), VcaSpecError> {
        let mut state: BTreeMap<ChannelId, u8> = BTreeMap::new();
        let mut stack: Vec<ChannelId> = Vec::new();
        for &node_id in self.nodes.keys() {
            if !state.contains_key(&node_id) {
                self.dfs_check_graph(node_id, &mut state, &mut stack)?;
            }
        }
        Ok(())
    }

    pub fn ancestors_of(&self, channel_id: ChannelId) -> Result<BTreeSet<ChannelId>, VcaSpecError> {
        let _ = self.channel(channel_id)?;
        let mut result = BTreeSet::new();
        let mut pending = Vec::new();
        if let Some(parents) = self.member_vcas.get(&channel_id) {
            for &p in parents {
                pending.push(p);
            }
        }
        while let Some(curr) = pending.pop() {
            if result.insert(curr) {
                if let Some(parents) = self.member_vcas.get(&curr) {
                    for &p in parents {
                        if !result.contains(&p) {
                            pending.push(p);
                        }
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn descendants_of(&self, vca_id: ChannelId) -> Result<BTreeSet<ChannelId>, VcaSpecError> {
        let node = self.channel(vca_id)?;
        if node.kind != ChannelKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster { id: vca_id });
        }
        let mut result = BTreeSet::new();
        let mut pending = Vec::new();
        if let Some(children) = self.vca_members.get(&vca_id) {
            for &c in children {
                pending.push(c);
            }
        }
        while let Some(curr) = pending.pop() {
            if result.insert(curr) {
                if let Some(children) = self.vca_members.get(&curr) {
                    for &c in children {
                        if !result.contains(&c) {
                            pending.push(c);
                        }
                    }
                }
            }
        }
        Ok(result)
    }

    pub fn resolve_effective_gain(
        &self,
        channel_id: ChannelId,
    ) -> Result<EffectiveGainBreakdown, VcaSpecError> {
        self.resolve_effective_gain_internal(channel_id, None)
    }

    pub fn resolve_effective_gain_at(
        &self,
        channel_id: ChannelId,
        tick: u64,
    ) -> Result<EffectiveGainBreakdown, VcaSpecError> {
        self.resolve_effective_gain_internal(channel_id, Some(tick))
    }

    fn resolve_effective_gain_internal(
        &self,
        channel_id: ChannelId,
        tick: Option<u64>,
    ) -> Result<EffectiveGainBreakdown, VcaSpecError> {
        let node = self.channel(channel_id)?;
        let base_fader_db = node.fader_at(tick);
        let ancestors = self.ancestors_of(channel_id)?;
        let mut ancestor_vca_contributions = BTreeMap::new();
        let mut total_vca_offset_db = DEFAULT_UNITY_DB;
        let mut any_vca_silent = false;

        for ancestor_id in ancestors {
            let ancestor_node = self.channel(ancestor_id)?;
            let vca_fader = ancestor_node.fader_at(tick);
            let vca_trim = ancestor_node.trim.effective_offset_db();
            let combined = if vca_fader.is_silent() {
                any_vca_silent = true;
                GainDb::neg_inf()
            } else {
                let sum = vca_fader.as_db() + vca_trim;
                total_vca_offset_db += sum;
                GainDb::clamped(sum)
            };
            ancestor_vca_contributions.insert(ancestor_id, combined);
        }

        if any_vca_silent {
            total_vca_offset_db = f64::NEG_INFINITY;
        }

        let trim_offset_db = node.trim.effective_offset_db();
        let unclamped_db = if base_fader_db.is_silent() || any_vca_silent {
            f64::NEG_INFINITY
        } else {
            base_fader_db.as_db() + total_vca_offset_db + trim_offset_db
        };

        let was_clamped_high = unclamped_db.is_finite() && unclamped_db > MAX_FADER_GAIN_DB;
        let was_clamped_silent =
            unclamped_db == f64::NEG_INFINITY || unclamped_db < MIN_FINITE_GAIN_DB;
        let effective_db = GainDb::clamped(unclamped_db);

        Ok(EffectiveGainBreakdown {
            channel_id,
            base_fader_db,
            ancestor_vca_contributions,
            total_vca_offset_db,
            trim_offset_db,
            unclamped_db,
            effective_db,
            was_clamped_high,
            was_clamped_silent,
        })
    }

    pub fn resolve_send_levels(
        &self,
        channel_id: ChannelId,
    ) -> Result<Vec<EffectiveSendLevel>, VcaSpecError> {
        self.resolve_send_levels_internal(channel_id, None)
    }

    pub fn resolve_send_levels_at(
        &self,
        channel_id: ChannelId,
        tick: u64,
    ) -> Result<Vec<EffectiveSendLevel>, VcaSpecError> {
        self.resolve_send_levels_internal(channel_id, Some(tick))
    }

    fn resolve_send_levels_internal(
        &self,
        channel_id: ChannelId,
        tick: Option<u64>,
    ) -> Result<Vec<EffectiveSendLevel>, VcaSpecError> {
        let node = self.channel(channel_id)?;
        let gain_breakdown = self.resolve_effective_gain_internal(channel_id, tick)?;
        let mute_solo = self.resolve_mute_solo(channel_id)?;

        let mut results = Vec::with_capacity(node.sends.len());
        for slot in node.sends.values() {
            match slot.tap_point {
                SendTapPoint::PreFader => {
                    let effectively_muted =
                        slot.muted || (slot.follow_vca_mute && mute_solo.muted_by_vca);
                    results.push(EffectiveSendLevel {
                        send_id: slot.id,
                        tap_point: slot.tap_point,
                        nominal_level_db: slot.level_db,
                        vca_applied_offset_db: DEFAULT_UNITY_DB,
                        effective_level_db: slot.level_db,
                        effectively_muted,
                    });
                }
                SendTapPoint::PostFader => {
                    let vca_applied_offset_db = if gain_breakdown.base_fader_db.is_silent()
                        || gain_breakdown.total_vca_offset_db == f64::NEG_INFINITY
                    {
                        f64::NEG_INFINITY
                    } else {
                        gain_breakdown.total_vca_offset_db + gain_breakdown.trim_offset_db
                    };
                    let raw_level = if slot.level_db.is_silent()
                        || vca_applied_offset_db == f64::NEG_INFINITY
                    {
                        f64::NEG_INFINITY
                    } else {
                        slot.level_db.as_db() + vca_applied_offset_db
                    };
                    let effectively_muted =
                        slot.muted || (slot.follow_vca_mute && mute_solo.effectively_muted);
                    results.push(EffectiveSendLevel {
                        send_id: slot.id,
                        tap_point: slot.tap_point,
                        nominal_level_db: slot.level_db,
                        vca_applied_offset_db,
                        effective_level_db: GainDb::clamped(raw_level),
                        effectively_muted,
                    });
                }
            }
        }
        Ok(results)
    }

    pub fn resolve_mute_solo(
        &self,
        channel_id: ChannelId,
    ) -> Result<EffectiveMuteSolo, VcaSpecError> {
        let node = self.channel(channel_id)?;
        let (muted_by_vca_raw, soloed_by_vca_raw) = self.ancestor_mute_solo_flags(channel_id)?;

        let mute_override = node.mute_solo.independent_mute_override && muted_by_vca_raw;
        let solo_override = node.mute_solo.independent_solo_override && soloed_by_vca_raw;

        let muted_by_vca = muted_by_vca_raw && !node.mute_solo.independent_mute_override;
        let soloed_by_vca = soloed_by_vca_raw && !node.mute_solo.independent_solo_override;
        let effectively_soloed = node.mute_solo.soloed || soloed_by_vca;

        let any_track_soloed = self.any_audio_track_effectively_soloed()?;
        let muted_by_other_solo = node.kind == ChannelKind::AudioTrack
            && any_track_soloed
            && !effectively_soloed
            && !node.mute_solo.solo_safe;

        let effectively_muted = node.mute_solo.muted || muted_by_vca || muted_by_other_solo;
        let override_applied = mute_override || solo_override;

        Ok(EffectiveMuteSolo {
            channel_id,
            effectively_muted,
            effectively_soloed,
            muted_by_vca,
            muted_by_other_solo,
            soloed_by_vca,
            override_applied,
        })
    }

    pub fn activate_spill(
        &mut self,
        vca_id: ChannelId,
        include_nested_members: bool,
    ) -> Result<&VcaSpillState, VcaSpecError> {
        let node = self.channel(vca_id)?;
        if node.kind != ChannelKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster { id: vca_id });
        }
        let members = if include_nested_members {
            self.descendants_of(vca_id)?
        } else {
            match self.vca_members.get(&vca_id) {
                Some(direct) => direct.clone(),
                None => BTreeSet::new(),
            }
        };
        let mut visible = Vec::with_capacity(members.len() + 1);
        visible.push(vca_id);
        visible.extend(members);

        self.spill = VcaSpillState {
            active_vca: Some(vca_id),
            include_nested_members,
            visible_channels: visible,
        };
        Ok(&self.spill)
    }

    pub fn clear_spill(&mut self) {
        self.spill = VcaSpillState::default();
    }

    pub fn spill_state(&self) -> &VcaSpillState {
        &self.spill
    }

    pub fn coalesce_vca(
        &mut self,
        vca_id: ChannelId,
        policy: CoalescePolicy,
    ) -> Result<CoalesceReport, VcaSpecError> {
        let vca_snapshot = self.channel(vca_id)?.clone();
        if vca_snapshot.kind != ChannelKind::VcaMaster {
            return Err(VcaSpecError::NotAVcaMaster { id: vca_id });
        }

        let target_ids: BTreeSet<ChannelId> = if policy.include_nested_vca_members {
            self.descendants_of(vca_id)?
                .into_iter()
                .filter(|id| {
                    matches!(
                        self.nodes.get(id).map(|n| n.kind),
                        Some(ChannelKind::AudioTrack)
                    )
                })
                .collect()
        } else {
            match self.vca_members.get(&vca_id) {
                Some(direct) => direct.clone(),
                None => BTreeSet::new(),
            }
        };

        let vca_trim_db = vca_snapshot.trim.effective_offset_db();
        let vca_static_offset = if vca_snapshot.fader_db.is_silent() {
            f64::NEG_INFINITY
        } else {
            vca_snapshot.fader_db.as_db() + vca_trim_db
        };
        let vca_ticks = vca_snapshot.automation.ticks();
        let vca_prev_auto_len = vca_snapshot.automation.len();

        let mut affected_members = Vec::with_capacity(target_ids.len());

        for member_id in &target_ids {
            let member = match self.nodes.get_mut(member_id) {
                Some(m) => m,
                None => return Err(VcaSpecError::ChannelNotFound { id: *member_id }),
            };
            let old_fader_db = member.fader_db;
            let member_trim_absorb = if policy.absorb_trim_into_fader {
                member.trim.effective_offset_db()
            } else {
                DEFAULT_UNITY_DB
            };

            let new_static_raw =
                if old_fader_db.is_silent() || vca_static_offset == f64::NEG_INFINITY {
                    f64::NEG_INFINITY
                } else {
                    old_fader_db.as_db() + vca_static_offset + member_trim_absorb
                };
            let new_fader_db = GainDb::clamped(new_static_raw);

            let mut union_ticks = vca_ticks.clone();
            union_ticks.extend(member.automation.ticks());

            let mut merged_lane = AutomationLane::new();
            let mut clamped_points = 0usize;

            if !union_ticks.is_empty() {
                for tick in union_ticks {
                    let m_val = match member.automation.sample_at(tick) {
                        Some(g) => g,
                        None => old_fader_db,
                    };
                    let v_val = match vca_snapshot.automation.sample_at(tick) {
                        Some(g) => g,
                        None => vca_snapshot.fader_db,
                    };
                    let raw = if m_val.is_silent() || v_val.is_silent() {
                        f64::NEG_INFINITY
                    } else {
                        m_val.as_db() + v_val.as_db() + vca_trim_db + member_trim_absorb
                    };
                    if raw.is_finite() && (raw > MAX_FADER_GAIN_DB || raw < MIN_FINITE_GAIN_DB) {
                        clamped_points += 1;
                    }
                    merged_lane.set_point(tick, GainDb::clamped(raw));
                }
            }

            let merged_count = merged_lane.len();
            member.fader_db = new_fader_db;
            member.automation = merged_lane;
            if policy.absorb_trim_into_fader {
                member.trim.offset_db = DEFAULT_UNITY_DB;
            }

            affected_members.push(CoalesceMemberReport {
                member_id: *member_id,
                old_fader_db,
                new_fader_db,
                merged_automation_points: merged_count,
                clamped_points,
            });
        }

        if let Some(vca_mut) = self.nodes.get_mut(&vca_id) {
            vca_mut.fader_db = GainDb::unity();
            vca_mut.trim.offset_db = DEFAULT_UNITY_DB;
            vca_mut.automation.clear();
        }

        if policy.detach_members_after_coalesce {
            let direct_to_detach: Vec<ChannelId> = match self.vca_members.get(&vca_id) {
                Some(set) => set.iter().copied().collect(),
                None => Vec::new(),
            };
            for member_id in direct_to_detach {
                let _ = self.detach_member(vca_id, member_id)?;
            }
        }

        Ok(CoalesceReport {
            vca_id,
            vca_previous_fader_db: vca_snapshot.fader_db,
            vca_previous_automation_points: vca_prev_auto_len,
            affected_members,
        })
    }

    fn ancestor_mute_solo_flags(
        &self,
        channel_id: ChannelId,
    ) -> Result<(bool, bool), VcaSpecError> {
        let ancestors = self.ancestors_of(channel_id)?;
        let mut any_muted = false;
        let mut any_soloed = false;
        for ancestor_id in ancestors {
            let ancestor = self.channel(ancestor_id)?;
            if ancestor.mute_solo.muted {
                any_muted = true;
            }
            if ancestor.mute_solo.soloed {
                any_soloed = true;
            }
        }
        Ok((any_muted, any_soloed))
    }

    fn any_audio_track_effectively_soloed(&self) -> Result<bool, VcaSpecError> {
        for node in self.nodes.values() {
            if node.kind != ChannelKind::AudioTrack {
                continue;
            }
            let (_, soloed_by_vca_raw) = self.ancestor_mute_solo_flags(node.id)?;
            let soloed_by_vca = soloed_by_vca_raw && !node.mute_solo.independent_solo_override;
            if node.mute_solo.soloed || soloed_by_vca {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn dfs_find_path(
        &self,
        current: ChannelId,
        target: ChannelId,
        visited: &mut BTreeSet<ChannelId>,
        path: &mut Vec<ChannelId>,
    ) -> bool {
        if !visited.insert(current) {
            return false;
        }
        path.push(current);
        if current == target {
            return true;
        }
        if let Some(children) = self.vca_members.get(&current) {
            for &child in children {
                if self.dfs_find_path(child, target, visited, path) {
                    return true;
                }
            }
        }
        path.pop();
        false
    }

    fn dfs_check_graph(
        &self,
        current: ChannelId,
        state: &mut BTreeMap<ChannelId, u8>,
        stack: &mut Vec<ChannelId>,
    ) -> Result<(), VcaSpecError> {
        state.insert(current, 1);
        stack.push(current);
        if let Some(children) = self.vca_members.get(&current) {
            for &child in children {
                match state.get(&child).copied() {
                    Some(1) => {
                        let mut cycle = stack.clone();
                        cycle.push(child);
                        return Err(VcaSpecError::CycleDetected {
                            vca_id: current,
                            member_id: child,
                            path: cycle,
                        });
                    }
                    Some(2) => {}
                    _ => {
                        self.dfs_check_graph(child, state, stack)?;
                    }
                }
            }
        }
        stack.pop();
        state.insert(current, 2);
        Ok(())
    }

    fn refresh_spill_if_active(&mut self) {
        if let Some(vca_id) = self.spill.active_vca {
            let nested = self.spill.include_nested_members;
            let _ = self.activate_spill(vca_id, nested);
        }
    }
}

#[cfg(test)]
mod tests;
