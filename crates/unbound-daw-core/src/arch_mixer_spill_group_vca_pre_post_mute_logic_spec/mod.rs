use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MuteGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VcaGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpillGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExclusiveClusterId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SignalTapPoint {
    PreInsert,
    PostInsert,
    PreFader,
    PostFader,
}

impl SignalTapPoint {
    pub fn is_pre_listen_path(self) -> bool {
        matches!(self, Self::PreInsert | Self::PreFader)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteSourceKind {
    ManualChannel,
    MuteGroup,
    VcaMaster,
    SpillMaster,
    SystemSafety,
}

impl MuteSourceKind {
    pub fn tie_break_rank(self) -> u8 {
        match self {
            Self::ManualChannel => 1,
            Self::MuteGroup => 2,
            Self::VcaMaster => 3,
            Self::SpillMaster => 4,
            Self::SystemSafety => 5,
        }
    }

    pub fn is_system_safety(self) -> bool {
        matches!(self, Self::SystemSafety)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteSwitchMode {
    Latch,
    Momentary,
    ExclusiveRadio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreListenSafeState {
    Disabled,
    CueSafeBypass,
    PflAflSafeBypass,
}

impl PreListenSafeState {
    pub fn bypasses_tap(self, tap_point: SignalTapPoint) -> bool {
        match self {
            Self::Disabled => false,
            Self::CueSafeBypass => matches!(tap_point, SignalTapPoint::PreFader),
            Self::PflAflSafeBypass => tap_point.is_pre_listen_path(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MuteGroupSpecError {
    DuplicateChannel(ChannelId),
    DuplicateMuteGroup(MuteGroupId),
    DuplicateVcaGroup(VcaGroupId),
    DuplicateSpillGroup(SpillGroupId),
    UnknownChannel(ChannelId),
    UnknownMuteGroup(MuteGroupId),
    UnknownVcaGroup(VcaGroupId),
    UnknownSpillGroup(SpillGroupId),
    EmptyGroupName,
    MissingExclusiveCluster(MuteGroupId),
    EmptyMaskedTaps(MuteGroupId),
    InvalidPriority { source_id: u64, priority: u16 },
    NotMomentaryGroup(MuteGroupId),
    SystemSafetyConflict(ChannelId),
}

impl fmt::Display for MuteGroupSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateChannel(id) => write!(f, "通道编号重复: {}", id.0),
            Self::DuplicateMuteGroup(id) => write!(f, "静音编组编号重复: {}", id.0),
            Self::DuplicateVcaGroup(id) => write!(f, "VCA编组编号重复: {}", id.0),
            Self::DuplicateSpillGroup(id) => write!(f, "溢出展开编组编号重复: {}", id.0),
            Self::UnknownChannel(id) => write!(f, "未找到指定通道: {}", id.0),
            Self::UnknownMuteGroup(id) => write!(f, "未找到指定静音编组: {}", id.0),
            Self::UnknownVcaGroup(id) => write!(f, "未找到指定VCA编组: {}", id.0),
            Self::UnknownSpillGroup(id) => write!(f, "未找到指定溢出展开编组: {}", id.0),
            Self::EmptyGroupName => write!(f, "编组名称不能为空"),
            Self::MissingExclusiveCluster(id) => {
                write!(f, "互斥切换静音编组缺少互斥簇编号: {}", id.0)
            }
            Self::EmptyMaskedTaps(id) => write!(f, "静音编组至少需要指定一个信号抽头点: {}", id.0),
            Self::InvalidPriority {
                source_id,
                priority,
            } => write!(f, "源编号 {} 的优先级 {} 超出有效范围", source_id, priority),
            Self::NotMomentaryGroup(id) => write!(f, "编组 {} 不是瞬时点动模式", id.0),
            Self::SystemSafetyConflict(id) => {
                write!(f, "通道 {} 受系统安全静音锁定，无法旁通", id.0)
            }
        }
    }
}

impl std::error::Error for MuteGroupSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMuteState {
    pub id: ChannelId,
    pub label: String,
    pub manual_muted: bool,
    pub manual_priority: u16,
    pub system_safety_muted: bool,
    pub pre_listen_safe: PreListenSafeState,
    pub manual_taps: BTreeSet<SignalTapPoint>,
}

impl ChannelMuteState {
    pub fn new(id: ChannelId, label: impl Into<String>) -> Self {
        let mut manual_taps = BTreeSet::new();
        manual_taps.insert(SignalTapPoint::PreFader);
        manual_taps.insert(SignalTapPoint::PostFader);
        Self {
            id,
            label: label.into(),
            manual_muted: false,
            manual_priority: 100,
            system_safety_muted: false,
            pre_listen_safe: PreListenSafeState::Disabled,
            manual_taps,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteGroupConfig {
    pub id: MuteGroupId,
    pub name: String,
    pub priority: u16,
    pub active: bool,
    pub switch_mode: MuteSwitchMode,
    pub exclusive_cluster: Option<ExclusiveClusterId>,
    pub masked_taps: BTreeSet<SignalTapPoint>,
    pub members: BTreeSet<ChannelId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcaMuteConfig {
    pub id: VcaGroupId,
    pub name: String,
    pub priority: u16,
    pub active: bool,
    pub masked_taps: BTreeSet<SignalTapPoint>,
    pub members: BTreeSet<ChannelId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillGroupConfig {
    pub id: SpillGroupId,
    pub name: String,
    pub priority: u16,
    pub active: bool,
    pub override_mute_groups: bool,
    pub respects_pre_listen_safe: bool,
    pub masked_taps: BTreeSet<SignalTapPoint>,
    pub members: BTreeSet<ChannelId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteContributor {
    pub source_kind: MuteSourceKind,
    pub source_id: u64,
    pub priority: u16,
    pub blocked_by_safe_bypass: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveMuteDecision {
    pub channel_id: ChannelId,
    pub tap_point: SignalTapPoint,
    pub is_muted: bool,
    pub effective_source: Option<MuteSourceKind>,
    pub effective_source_id: Option<u64>,
    pub effective_priority: Option<u16>,
    pub pre_listen_bypassed: bool,
    pub contributors: Vec<MuteContributor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExclusiveSwitchTransition {
    pub target_group: MuteGroupId,
    pub new_active: bool,
    pub deactivated_peers: BTreeSet<MuteGroupId>,
    pub affected_channels: BTreeSet<ChannelId>,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteMatrixSummary {
    pub total_channels: usize,
    pub muted_post_fader: usize,
    pub muted_pre_fader: usize,
    pub pre_listen_bypassed_channels: usize,
    pub active_mute_groups: usize,
    pub active_vca_groups: usize,
    pub active_spill_groups: usize,
    pub epoch: u64,
}

#[derive(Debug, Clone, Default)]
pub struct MuteMatrixEngine {
    channels: BTreeMap<ChannelId, ChannelMuteState>,
    mute_groups: BTreeMap<MuteGroupId, MuteGroupConfig>,
    vca_groups: BTreeMap<VcaGroupId, VcaMuteConfig>,
    spill_groups: BTreeMap<SpillGroupId, SpillGroupConfig>,
    exclusive_clusters: BTreeMap<ExclusiveClusterId, BTreeSet<MuteGroupId>>,
    epoch: u64,
}

fn validate_priority(source_id: u64, priority: u16) -> Result<(), MuteGroupSpecError> {
    if priority == 0 || priority > 10_000 {
        return Err(MuteGroupSpecError::InvalidPriority {
            source_id,
            priority,
        });
    }
    Ok(())
}

impl MuteMatrixEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn register_channel(
        &mut self,
        channel: ChannelMuteState,
    ) -> Result<(), MuteGroupSpecError> {
        if self.channels.contains_key(&channel.id) {
            return Err(MuteGroupSpecError::DuplicateChannel(channel.id));
        }
        validate_priority(channel.id.0, channel.manual_priority)?;
        self.channels.insert(channel.id, channel);
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn register_mute_group(
        &mut self,
        group: MuteGroupConfig,
    ) -> Result<(), MuteGroupSpecError> {
        if self.mute_groups.contains_key(&group.id) {
            return Err(MuteGroupSpecError::DuplicateMuteGroup(group.id));
        }
        if group.name.trim().is_empty() {
            return Err(MuteGroupSpecError::EmptyGroupName);
        }
        validate_priority(group.id.0, group.priority)?;
        if group.masked_taps.is_empty() {
            return Err(MuteGroupSpecError::EmptyMaskedTaps(group.id));
        }
        if group.switch_mode == MuteSwitchMode::ExclusiveRadio && group.exclusive_cluster.is_none()
        {
            return Err(MuteGroupSpecError::MissingExclusiveCluster(group.id));
        }
        for member in &group.members {
            if !self.channels.contains_key(member) {
                return Err(MuteGroupSpecError::UnknownChannel(*member));
            }
        }
        if let Some(cluster_id) = group.exclusive_cluster {
            self.exclusive_clusters
                .entry(cluster_id)
                .or_default()
                .insert(group.id);
        }
        let target_id = group.id;
        let should_enforce = group.active && group.switch_mode == MuteSwitchMode::ExclusiveRadio;
        self.mute_groups.insert(target_id, group);
        if should_enforce {
            let _ = self.deactivate_cluster_peers(target_id);
        }
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn register_vca_group(&mut self, vca: VcaMuteConfig) -> Result<(), MuteGroupSpecError> {
        if self.vca_groups.contains_key(&vca.id) {
            return Err(MuteGroupSpecError::DuplicateVcaGroup(vca.id));
        }
        if vca.name.trim().is_empty() {
            return Err(MuteGroupSpecError::EmptyGroupName);
        }
        validate_priority(vca.id.0, vca.priority)?;
        for member in &vca.members {
            if !self.channels.contains_key(member) {
                return Err(MuteGroupSpecError::UnknownChannel(*member));
            }
        }
        self.vca_groups.insert(vca.id, vca);
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn register_spill_group(
        &mut self,
        spill: SpillGroupConfig,
    ) -> Result<(), MuteGroupSpecError> {
        if self.spill_groups.contains_key(&spill.id) {
            return Err(MuteGroupSpecError::DuplicateSpillGroup(spill.id));
        }
        if spill.name.trim().is_empty() {
            return Err(MuteGroupSpecError::EmptyGroupName);
        }
        validate_priority(spill.id.0, spill.priority)?;
        for member in &spill.members {
            if !self.channels.contains_key(member) {
                return Err(MuteGroupSpecError::UnknownChannel(*member));
            }
        }
        self.spill_groups.insert(spill.id, spill);
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn set_channel_manual_mute(
        &mut self,
        channel_id: ChannelId,
        muted: bool,
    ) -> Result<(), MuteGroupSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MuteGroupSpecError::UnknownChannel(channel_id))?;
        ch.manual_muted = muted;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn set_channel_system_safety_mute(
        &mut self,
        channel_id: ChannelId,
        safety_muted: bool,
    ) -> Result<(), MuteGroupSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MuteGroupSpecError::UnknownChannel(channel_id))?;
        ch.system_safety_muted = safety_muted;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn set_channel_pre_listen_safe(
        &mut self,
        channel_id: ChannelId,
        safe_state: PreListenSafeState,
    ) -> Result<(), MuteGroupSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(MuteGroupSpecError::UnknownChannel(channel_id))?;
        if ch.system_safety_muted && safe_state != PreListenSafeState::Disabled {
            return Err(MuteGroupSpecError::SystemSafetyConflict(channel_id));
        }
        ch.pre_listen_safe = safe_state;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    fn deactivate_cluster_peers(
        &mut self,
        group_id: MuteGroupId,
    ) -> (BTreeSet<MuteGroupId>, BTreeSet<ChannelId>) {
        let mut deactivated_peers = BTreeSet::new();
        let mut affected_channels = BTreeSet::new();
        let cluster_opt = self
            .mute_groups
            .get(&group_id)
            .and_then(|g| g.exclusive_cluster);
        if let Some(cluster_id) = cluster_opt
            && let Some(peer_ids) = self.exclusive_clusters.get(&cluster_id)
        {
            let candidates: Vec<MuteGroupId> = peer_ids
                .iter()
                .copied()
                .filter(|peer| *peer != group_id)
                .collect();
            for peer_id in candidates {
                if let Some(peer) = self.mute_groups.get_mut(&peer_id)
                    && peer.active
                {
                    peer.active = false;
                    deactivated_peers.insert(peer_id);
                    affected_channels.extend(peer.members.iter().copied());
                }
            }
        }
        (deactivated_peers, affected_channels)
    }

    pub fn set_mute_group_active(
        &mut self,
        group_id: MuteGroupId,
        active: bool,
    ) -> Result<ExclusiveSwitchTransition, MuteGroupSpecError> {
        let (switch_mode, mut affected_channels) = {
            let group = self
                .mute_groups
                .get_mut(&group_id)
                .ok_or(MuteGroupSpecError::UnknownMuteGroup(group_id))?;
            group.active = active;
            (group.switch_mode, group.members.clone())
        };
        let deactivated_peers = if active && switch_mode == MuteSwitchMode::ExclusiveRadio {
            let (peers, peer_channels) = self.deactivate_cluster_peers(group_id);
            affected_channels.extend(peer_channels);
            peers
        } else {
            BTreeSet::new()
        };
        self.epoch = self.epoch.saturating_add(1);
        Ok(ExclusiveSwitchTransition {
            target_group: group_id,
            new_active: active,
            deactivated_peers,
            affected_channels,
            epoch: self.epoch,
        })
    }

    pub fn release_momentary_group(
        &mut self,
        group_id: MuteGroupId,
    ) -> Result<ExclusiveSwitchTransition, MuteGroupSpecError> {
        let mode = self
            .mute_groups
            .get(&group_id)
            .ok_or(MuteGroupSpecError::UnknownMuteGroup(group_id))?
            .switch_mode;
        if mode != MuteSwitchMode::Momentary {
            return Err(MuteGroupSpecError::NotMomentaryGroup(group_id));
        }
        self.set_mute_group_active(group_id, false)
    }

    pub fn set_vca_active(
        &mut self,
        vca_id: VcaGroupId,
        active: bool,
    ) -> Result<(), MuteGroupSpecError> {
        let vca = self
            .vca_groups
            .get_mut(&vca_id)
            .ok_or(MuteGroupSpecError::UnknownVcaGroup(vca_id))?;
        vca.active = active;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn set_spill_active(
        &mut self,
        spill_id: SpillGroupId,
        active: bool,
    ) -> Result<(), MuteGroupSpecError> {
        let spill = self
            .spill_groups
            .get_mut(&spill_id)
            .ok_or(MuteGroupSpecError::UnknownSpillGroup(spill_id))?;
        spill.active = active;
        self.epoch = self.epoch.saturating_add(1);
        Ok(())
    }

    pub fn evaluate_channel_mute(
        &self,
        channel_id: ChannelId,
        tap_point: SignalTapPoint,
    ) -> Result<EffectiveMuteDecision, MuteGroupSpecError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(MuteGroupSpecError::UnknownChannel(channel_id))?;

        let bypass_active = ch.pre_listen_safe.bypasses_tap(tap_point);
        let mut contributors = Vec::new();
        let mut spill_overrides_mute_groups = false;

        for spill in self.spill_groups.values() {
            if spill.active && spill.members.contains(&channel_id) && spill.override_mute_groups {
                spill_overrides_mute_groups = true;
            }
        }

        if ch.system_safety_muted {
            contributors.push(MuteContributor {
                source_kind: MuteSourceKind::SystemSafety,
                source_id: ch.id.0,
                priority: u16::MAX,
                blocked_by_safe_bypass: false,
            });
        }

        if ch.manual_muted && ch.manual_taps.contains(&tap_point) {
            contributors.push(MuteContributor {
                source_kind: MuteSourceKind::ManualChannel,
                source_id: ch.id.0,
                priority: ch.manual_priority,
                blocked_by_safe_bypass: bypass_active,
            });
        }

        for group in self.mute_groups.values() {
            if group.active
                && group.members.contains(&channel_id)
                && group.masked_taps.contains(&tap_point)
            {
                let suppressed = spill_overrides_mute_groups && group.priority < 9_000;
                if !suppressed {
                    contributors.push(MuteContributor {
                        source_kind: MuteSourceKind::MuteGroup,
                        source_id: group.id.0,
                        priority: group.priority,
                        blocked_by_safe_bypass: bypass_active,
                    });
                }
            }
        }

        for vca in self.vca_groups.values() {
            if vca.active
                && vca.members.contains(&channel_id)
                && vca.masked_taps.contains(&tap_point)
            {
                contributors.push(MuteContributor {
                    source_kind: MuteSourceKind::VcaMaster,
                    source_id: vca.id.0,
                    priority: vca.priority,
                    blocked_by_safe_bypass: bypass_active,
                });
            }
        }

        for spill in self.spill_groups.values() {
            if spill.active
                && spill.members.contains(&channel_id)
                && spill.masked_taps.contains(&tap_point)
            {
                let blocked = bypass_active && spill.respects_pre_listen_safe;
                contributors.push(MuteContributor {
                    source_kind: MuteSourceKind::SpillMaster,
                    source_id: spill.id.0,
                    priority: spill.priority,
                    blocked_by_safe_bypass: blocked,
                });
            }
        }

        contributors.sort_by(|a, b| {
            b.priority
                .cmp(&a.priority)
                .then_with(|| {
                    b.source_kind
                        .tie_break_rank()
                        .cmp(&a.source_kind.tie_break_rank())
                })
                .then_with(|| a.source_id.cmp(&b.source_id))
        });

        let winning = contributors
            .iter()
            .find(|c| !c.blocked_by_safe_bypass)
            .cloned();

        let pre_listen_bypassed = bypass_active
            && contributors
                .iter()
                .any(|c| c.blocked_by_safe_bypass && !c.source_kind.is_system_safety())
            && winning.is_none();

        Ok(EffectiveMuteDecision {
            channel_id,
            tap_point,
            is_muted: winning.is_some(),
            effective_source: winning.as_ref().map(|c| c.source_kind),
            effective_source_id: winning.as_ref().map(|c| c.source_id),
            effective_priority: winning.as_ref().map(|c| c.priority),
            pre_listen_bypassed,
            contributors,
        })
    }

    pub fn evaluate_all_channels(
        &self,
        tap_point: SignalTapPoint,
    ) -> BTreeMap<ChannelId, EffectiveMuteDecision> {
        let mut out = BTreeMap::new();
        for ch_id in self.channels.keys().copied() {
            if let Ok(decision) = self.evaluate_channel_mute(ch_id, tap_point) {
                out.insert(ch_id, decision);
            }
        }
        out
    }

    pub fn summarize(&self) -> MuteMatrixSummary {
        let post = self.evaluate_all_channels(SignalTapPoint::PostFader);
        let pre = self.evaluate_all_channels(SignalTapPoint::PreFader);
        MuteMatrixSummary {
            total_channels: self.channels.len(),
            muted_post_fader: post.values().filter(|d| d.is_muted).count(),
            muted_pre_fader: pre.values().filter(|d| d.is_muted).count(),
            pre_listen_bypassed_channels: pre.values().filter(|d| d.pre_listen_bypassed).count(),
            active_mute_groups: self.mute_groups.values().filter(|g| g.active).count(),
            active_vca_groups: self.vca_groups.values().filter(|v| v.active).count(),
            active_spill_groups: self.spill_groups.values().filter(|s| s.active).count(),
            epoch: self.epoch,
        }
    }
}

#[cfg(test)]
mod tests;
