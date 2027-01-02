use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DcaId(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloBusMode {
    Sip,
    Afl,
    Pfl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloPolicy {
    Exclusive,
    Additive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloTarget {
    Channel(ChannelId),
    Dca(DcaId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectiveMuteReason {
    Unmuted,
    DirectMute,
    DcaMute(DcaId),
    ImplicitSipMute,
    BothDirectAndDca(DcaId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SafeLockFlags {
    pub solo_safe: bool,
    pub mute_safe: bool,
    pub dca_lock: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelNode {
    pub id: ChannelId,
    pub direct_mute: bool,
    pub direct_solo: bool,
    pub solo_mode: SoloBusMode,
    pub fader_db: f64,
    pub safe: SafeLockFlags,
}

impl ChannelNode {
    pub fn new(id: ChannelId) -> Self {
        Self {
            id,
            direct_mute: false,
            direct_solo: false,
            solo_mode: SoloBusMode::Sip,
            fader_db: 0.0,
            safe: SafeLockFlags::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DcaGroup {
    pub id: DcaId,
    pub mute: bool,
    pub solo: bool,
    pub solo_mode: SoloBusMode,
    pub fader_offset_db: f64,
    pub members: BTreeSet<ChannelId>,
    pub parent_dca: Option<DcaId>,
}

impl DcaGroup {
    pub fn new(id: DcaId) -> Self {
        Self {
            id,
            mute: false,
            solo: false,
            solo_mode: SoloBusMode::Sip,
            fader_offset_db: 0.0,
            members: BTreeSet::new(),
            parent_dca: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CascadeConflictKind {
    DcaCycleDetected,
    SoloSafeProtectedSip,
    MuteSafeBlockedDcaMute,
    DcaLockRejectedMutation,
    MixedSoloModeFallbackToAfl,
    ExclusiveSoloPreempted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadeConflict {
    pub kind: CascadeConflictKind,
    pub channel_id: Option<ChannelId>,
    pub dca_id: Option<DcaId>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelResolution {
    pub id: ChannelId,
    pub effective_muted: bool,
    pub mute_reason: EffectiveMuteReason,
    pub effective_solo: bool,
    pub monitor_tap: Option<SoloBusMode>,
    pub effective_fader_db: f64,
    pub protected_by_solo_safe: bool,
    pub protected_by_mute_safe: bool,
    pub contributing_dcas: BTreeSet<DcaId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MonitorBusState {
    pub active_mode: Option<SoloBusMode>,
    pub sip_active: bool,
    pub routed_channels: BTreeSet<ChannelId>,
    pub pre_fader_channels: BTreeSet<ChannelId>,
    pub after_fader_channels: BTreeSet<ChannelId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CascadeResolution {
    pub channels: BTreeMap<ChannelId, ChannelResolution>,
    pub monitor_bus: MonitorBusState,
    pub conflicts: Vec<CascadeConflict>,
    pub active_solo_count: usize,
    pub muted_channel_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CascadeError {
    UnknownChannel(ChannelId),
    UnknownDca(DcaId),
    DuplicateChannel(ChannelId),
    DuplicateDca(DcaId),
    InvalidFaderValue(f64),
    DcaCycleDetected(DcaId),
    MaxCascadeDepthExceeded { dca: DcaId, max_depth: usize },
    DcaMemberLocked { dca: DcaId, channel: ChannelId },
    SelfParentDca(DcaId),
}

impl fmt::Display for CascadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownChannel(id) => write!(f, "未找到通道编号 {}", id.0),
            Self::UnknownDca(id) => write!(f, "未找到 DCA 编组编号 {}", id.0),
            Self::DuplicateChannel(id) => write!(f, "通道编号 {} 已存在，禁止重复注册", id.0),
            Self::DuplicateDca(id) => write!(f, "DCA 编组编号 {} 已存在，禁止重复注册", id.0),
            Self::InvalidFaderValue(val) => {
                write!(f, "推子增益值 {} 非法，必须为有限浮点数", val)
            }
            Self::DcaCycleDetected(id) => {
                write!(f, "检测到 DCA 编组 {} 存在循环嵌套依赖", id.0)
            }
            Self::MaxCascadeDepthExceeded { dca, max_depth } => {
                write!(f, "DCA 编组 {} 级联深度超过上限 {}", dca.0, max_depth)
            }
            Self::DcaMemberLocked { dca, channel } => {
                write!(
                    f,
                    "通道 {} 已启用 DCA 成员锁，拒绝修改 DCA 编组 {} 归属关系",
                    channel.0, dca.0
                )
            }
            Self::SelfParentDca(id) => {
                write!(f, "DCA 编组 {} 不能将自身设为父级编组", id.0)
            }
        }
    }
}

impl std::error::Error for CascadeError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CascadeConfig {
    pub max_cascade_depth: usize,
    pub default_solo_policy: SoloPolicy,
    pub default_solo_mode: SoloBusMode,
    pub prefer_afl_on_mixed_listen: bool,
    pub mute_safe_overrides_direct_mute: bool,
}

impl Default for CascadeConfig {
    fn default() -> Self {
        Self {
            max_cascade_depth: 8,
            default_solo_policy: SoloPolicy::Exclusive,
            default_solo_mode: SoloBusMode::Sip,
            prefer_afl_on_mixed_listen: true,
            mute_safe_overrides_direct_mute: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MixerCascadeEngine {
    config: CascadeConfig,
    channels: BTreeMap<ChannelId, ChannelNode>,
    dcas: BTreeMap<DcaId, DcaGroup>,
    solo_activation_order: Vec<(SoloTarget, u64)>,
    next_seq: u64,
}

impl MixerCascadeEngine {
    pub fn new(config: CascadeConfig) -> Self {
        Self {
            config,
            channels: BTreeMap::new(),
            dcas: BTreeMap::new(),
            solo_activation_order: Vec::new(),
            next_seq: 1,
        }
    }

    pub fn config(&self) -> &CascadeConfig {
        &self.config
    }

    pub fn register_channel(&mut self, node: ChannelNode) -> Result<(), CascadeError> {
        if self.channels.contains_key(&node.id) {
            return Err(CascadeError::DuplicateChannel(node.id));
        }
        if !node.fader_db.is_finite() {
            return Err(CascadeError::InvalidFaderValue(node.fader_db));
        }
        if node.direct_solo {
            self.record_solo_activation(SoloTarget::Channel(node.id));
        }
        self.channels.insert(node.id, node);
        Ok(())
    }

    pub fn register_dca(&mut self, group: DcaGroup) -> Result<(), CascadeError> {
        if self.dcas.contains_key(&group.id) {
            return Err(CascadeError::DuplicateDca(group.id));
        }
        if !group.fader_offset_db.is_finite() {
            return Err(CascadeError::InvalidFaderValue(group.fader_offset_db));
        }
        if group.parent_dca == Some(group.id) {
            return Err(CascadeError::SelfParentDca(group.id));
        }
        if let Some(parent_id) = group.parent_dca {
            if !self.dcas.contains_key(&parent_id) {
                return Err(CascadeError::UnknownDca(parent_id));
            }
        }
        for member in &group.members {
            if !self.channels.contains_key(member) {
                return Err(CascadeError::UnknownChannel(*member));
            }
        }
        if group.solo {
            self.record_solo_activation(SoloTarget::Dca(group.id));
        }
        self.dcas.insert(group.id, group);
        Ok(())
    }

    pub fn assign_member(
        &mut self,
        dca_id: DcaId,
        channel_id: ChannelId,
    ) -> Result<(), CascadeError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(CascadeError::UnknownChannel(channel_id))?;
        if ch.safe.dca_lock {
            return Err(CascadeError::DcaMemberLocked {
                dca: dca_id,
                channel: channel_id,
            });
        }
        let dca = self
            .dcas
            .get_mut(&dca_id)
            .ok_or(CascadeError::UnknownDca(dca_id))?;
        dca.members.insert(channel_id);
        Ok(())
    }

    pub fn remove_member(
        &mut self,
        dca_id: DcaId,
        channel_id: ChannelId,
    ) -> Result<(), CascadeError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(CascadeError::UnknownChannel(channel_id))?;
        if ch.safe.dca_lock {
            return Err(CascadeError::DcaMemberLocked {
                dca: dca_id,
                channel: channel_id,
            });
        }
        let dca = self
            .dcas
            .get_mut(&dca_id)
            .ok_or(CascadeError::UnknownDca(dca_id))?;
        dca.members.remove(&channel_id);
        Ok(())
    }

    pub fn set_channel_mute(
        &mut self,
        channel_id: ChannelId,
        muted: bool,
    ) -> Result<(), CascadeError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(CascadeError::UnknownChannel(channel_id))?;
        ch.direct_mute = muted;
        Ok(())
    }

    pub fn set_dca_mute(&mut self, dca_id: DcaId, muted: bool) -> Result<(), CascadeError> {
        let dca = self
            .dcas
            .get_mut(&dca_id)
            .ok_or(CascadeError::UnknownDca(dca_id))?;
        dca.mute = muted;
        Ok(())
    }

    pub fn set_channel_safe(
        &mut self,
        channel_id: ChannelId,
        safe: SafeLockFlags,
    ) -> Result<(), CascadeError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(CascadeError::UnknownChannel(channel_id))?;
        ch.safe = safe;
        Ok(())
    }

    pub fn set_dca_parent(
        &mut self,
        dca_id: DcaId,
        parent: Option<DcaId>,
    ) -> Result<(), CascadeError> {
        if !self.dcas.contains_key(&dca_id) {
            return Err(CascadeError::UnknownDca(dca_id));
        }
        if parent == Some(dca_id) {
            return Err(CascadeError::SelfParentDca(dca_id));
        }
        if let Some(parent_id) = parent {
            if !self.dcas.contains_key(&parent_id) {
                return Err(CascadeError::UnknownDca(parent_id));
            }
        }
        let old_parent = self.dcas.get(&dca_id).and_then(|d| d.parent_dca);
        if let Some(dca) = self.dcas.get_mut(&dca_id) {
            dca.parent_dca = parent;
        }
        if let Err(err) = self.validate_graph() {
            if let Some(dca) = self.dcas.get_mut(&dca_id) {
                dca.parent_dca = old_parent;
            }
            return Err(err);
        }
        Ok(())
    }

    pub fn toggle_channel_solo(
        &mut self,
        channel_id: ChannelId,
        enabled: bool,
        mode: SoloBusMode,
        policy: SoloPolicy,
    ) -> Result<Vec<CascadeConflict>, CascadeError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(CascadeError::UnknownChannel(channel_id));
        }
        let mut conflicts = Vec::new();
        if enabled && policy == SoloPolicy::Exclusive {
            conflicts.extend(self.preempt_other_solos(SoloTarget::Channel(channel_id)));
        }
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.direct_solo = enabled;
            ch.solo_mode = mode;
        }
        if enabled {
            self.record_solo_activation(SoloTarget::Channel(channel_id));
        } else {
            self.remove_solo_activation(SoloTarget::Channel(channel_id));
        }
        Ok(conflicts)
    }

    pub fn toggle_dca_solo(
        &mut self,
        dca_id: DcaId,
        enabled: bool,
        mode: SoloBusMode,
        policy: SoloPolicy,
    ) -> Result<Vec<CascadeConflict>, CascadeError> {
        if !self.dcas.contains_key(&dca_id) {
            return Err(CascadeError::UnknownDca(dca_id));
        }
        let mut conflicts = Vec::new();
        if enabled && policy == SoloPolicy::Exclusive {
            conflicts.extend(self.preempt_other_solos(SoloTarget::Dca(dca_id)));
        }
        if let Some(dca) = self.dcas.get_mut(&dca_id) {
            dca.solo = enabled;
            dca.solo_mode = mode;
        }
        if enabled {
            self.record_solo_activation(SoloTarget::Dca(dca_id));
        } else {
            self.remove_solo_activation(SoloTarget::Dca(dca_id));
        }
        Ok(conflicts)
    }

    pub fn clear_all_solos(&mut self) {
        for ch in self.channels.values_mut() {
            ch.direct_solo = false;
        }
        for dca in self.dcas.values_mut() {
            dca.solo = false;
        }
        self.solo_activation_order.clear();
    }

    pub fn clear_all_mutes(&mut self) {
        for ch in self.channels.values_mut() {
            ch.direct_mute = false;
        }
        for dca in self.dcas.values_mut() {
            dca.mute = false;
        }
    }

    pub fn validate_graph(&self) -> Result<(), CascadeError> {
        for dca_id in self.dcas.keys() {
            let mut visited = BTreeSet::new();
            let mut current = Some(*dca_id);
            let mut depth = 0usize;
            while let Some(id) = current {
                if !visited.insert(id) {
                    return Err(CascadeError::DcaCycleDetected(id));
                }
                depth += 1;
                if depth > self.config.max_cascade_depth {
                    return Err(CascadeError::MaxCascadeDepthExceeded {
                        dca: *dca_id,
                        max_depth: self.config.max_cascade_depth,
                    });
                }
                let node = self.dcas.get(&id).ok_or(CascadeError::UnknownDca(id))?;
                current = node.parent_dca;
            }
        }
        Ok(())
    }

    pub fn resolve(&self) -> Result<CascadeResolution, CascadeError> {
        self.validate_graph()?;

        let mut dca_ancestors: BTreeMap<DcaId, Vec<DcaId>> = BTreeMap::new();
        for dca_id in self.dcas.keys() {
            let mut chain = Vec::new();
            let mut current = Some(*dca_id);
            while let Some(id) = current {
                chain.push(id);
                current = self.dcas.get(&id).and_then(|d| d.parent_dca);
            }
            dca_ancestors.insert(*dca_id, chain);
        }

        let mut conflicts = Vec::new();
        let mut has_sip = false;
        let mut has_afl = false;
        let mut has_pfl = false;

        for ch in self.channels.values() {
            if ch.direct_solo {
                match ch.solo_mode {
                    SoloBusMode::Sip => has_sip = true,
                    SoloBusMode::Afl => has_afl = true,
                    SoloBusMode::Pfl => has_pfl = true,
                }
            }
        }
        for dca in self.dcas.values() {
            if dca.solo {
                match dca.solo_mode {
                    SoloBusMode::Sip => has_sip = true,
                    SoloBusMode::Afl => has_afl = true,
                    SoloBusMode::Pfl => has_pfl = true,
                }
            }
        }

        let monitor_active_mode = if has_afl && has_pfl && self.config.prefer_afl_on_mixed_listen {
            conflicts.push(CascadeConflict {
                kind: CascadeConflictKind::MixedSoloModeFallbackToAfl,
                channel_id: None,
                dca_id: None,
                message: String::from("同时存在 AFL 与 PFL 独奏监听，监听总线已按策略收敛为 AFL"),
            });
            Some(SoloBusMode::Afl)
        } else if has_afl {
            Some(SoloBusMode::Afl)
        } else if has_pfl {
            Some(SoloBusMode::Pfl)
        } else if has_sip {
            Some(SoloBusMode::Sip)
        } else {
            None
        };

        let mut monitor_bus = MonitorBusState {
            active_mode: monitor_active_mode,
            sip_active: has_sip,
            routed_channels: BTreeSet::new(),
            pre_fader_channels: BTreeSet::new(),
            after_fader_channels: BTreeSet::new(),
        };

        let mut resolved_channels = BTreeMap::new();
        let mut active_solo_count = 0usize;
        let mut muted_channel_count = 0usize;

        for (ch_id, ch) in &self.channels {
            let mut contributing_dcas = BTreeSet::new();
            for (dca_id, dca) in &self.dcas {
                if dca.members.contains(ch_id) {
                    if let Some(chain) = dca_ancestors.get(dca_id) {
                        for ancestor_id in chain {
                            contributing_dcas.insert(*ancestor_id);
                        }
                    }
                }
            }

            let mut dca_mute_source: Option<DcaId> = None;
            let mut dca_solo_mode: Option<SoloBusMode> = None;
            let mut total_offset_db = 0.0f64;

            for dca_id in &contributing_dcas {
                if let Some(dca) = self.dcas.get(dca_id) {
                    total_offset_db += dca.fader_offset_db;
                    if dca.mute && dca_mute_source.is_none() {
                        dca_mute_source = Some(*dca_id);
                    }
                    if dca.solo {
                        dca_solo_mode = match (dca_solo_mode, dca.solo_mode) {
                            (Some(SoloBusMode::Afl), _) | (_, SoloBusMode::Afl) => {
                                Some(SoloBusMode::Afl)
                            }
                            (Some(SoloBusMode::Pfl), _) | (_, SoloBusMode::Pfl) => {
                                Some(SoloBusMode::Pfl)
                            }
                            _ => Some(SoloBusMode::Sip),
                        };
                    }
                }
            }

            let effective_solo = ch.direct_solo || dca_solo_mode.is_some();
            let monitor_tap = if ch.direct_solo {
                Some(ch.solo_mode)
            } else {
                dca_solo_mode
            };

            if effective_solo {
                active_solo_count += 1;
                monitor_bus.routed_channels.insert(*ch_id);
                match monitor_tap {
                    Some(SoloBusMode::Pfl) => {
                        monitor_bus.pre_fader_channels.insert(*ch_id);
                    }
                    Some(SoloBusMode::Afl) => {
                        monitor_bus.after_fader_channels.insert(*ch_id);
                    }
                    _ => {}
                }
            }

            let mut protected_by_mute_safe = false;
            let effective_dca_mute = match dca_mute_source {
                Some(dca_id) if ch.safe.mute_safe => {
                    protected_by_mute_safe = true;
                    conflicts.push(CascadeConflict {
                        kind: CascadeConflictKind::MuteSafeBlockedDcaMute,
                        channel_id: Some(*ch_id),
                        dca_id: Some(dca_id),
                        message: format!(
                            "通道 {} 的静音安全锁已阻断 DCA 编组 {} 的级联静音",
                            ch_id.0, dca_id.0
                        ),
                    });
                    None
                }
                other => other,
            };

            let effective_direct_mute = if ch.direct_mute
                && self.config.mute_safe_overrides_direct_mute
                && ch.safe.mute_safe
            {
                protected_by_mute_safe = true;
                false
            } else {
                ch.direct_mute
            };

            let mut protected_by_solo_safe = false;
            let (effective_muted, mute_reason) = match (effective_direct_mute, effective_dca_mute) {
                (true, Some(dca_id)) => (true, EffectiveMuteReason::BothDirectAndDca(dca_id)),
                (true, None) => (true, EffectiveMuteReason::DirectMute),
                (false, Some(dca_id)) => (true, EffectiveMuteReason::DcaMute(dca_id)),
                (false, None) => {
                    if has_sip && !effective_solo {
                        if ch.safe.solo_safe {
                            protected_by_solo_safe = true;
                            conflicts.push(CascadeConflict {
                                kind: CascadeConflictKind::SoloSafeProtectedSip,
                                channel_id: Some(*ch_id),
                                dca_id: None,
                                message: format!(
                                    "通道 {} 的独奏安全锁已豁免破坏性原位独奏（SIP）隐式静音",
                                    ch_id.0
                                ),
                            });
                            (false, EffectiveMuteReason::Unmuted)
                        } else {
                            (true, EffectiveMuteReason::ImplicitSipMute)
                        }
                    } else {
                        (false, EffectiveMuteReason::Unmuted)
                    }
                }
            };

            if effective_muted {
                muted_channel_count += 1;
            }

            resolved_channels.insert(
                *ch_id,
                ChannelResolution {
                    id: *ch_id,
                    effective_muted,
                    mute_reason,
                    effective_solo,
                    monitor_tap,
                    effective_fader_db: ch.fader_db + total_offset_db,
                    protected_by_solo_safe,
                    protected_by_mute_safe,
                    contributing_dcas,
                },
            );
        }

        Ok(CascadeResolution {
            channels: resolved_channels,
            monitor_bus,
            conflicts,
            active_solo_count,
            muted_channel_count,
        })
    }

    fn preempt_other_solos(&mut self, keep: SoloTarget) -> Vec<CascadeConflict> {
        let mut conflicts = Vec::new();
        for ch in self.channels.values_mut() {
            if ch.direct_solo && keep != SoloTarget::Channel(ch.id) {
                ch.direct_solo = false;
                conflicts.push(CascadeConflict {
                    kind: CascadeConflictKind::ExclusiveSoloPreempted,
                    channel_id: Some(ch.id),
                    dca_id: None,
                    message: format!("独占独奏策略已抢占并关闭通道 {} 的原独奏状态", ch.id.0),
                });
            }
        }
        for dca in self.dcas.values_mut() {
            if dca.solo && keep != SoloTarget::Dca(dca.id) {
                dca.solo = false;
                conflicts.push(CascadeConflict {
                    kind: CascadeConflictKind::ExclusiveSoloPreempted,
                    channel_id: None,
                    dca_id: Some(dca.id),
                    message: format!(
                        "独占独奏策略已抢占并关闭 DCA 编组 {} 的原独奏状态",
                        dca.id.0
                    ),
                });
            }
        }
        self.solo_activation_order
            .retain(|(target, _)| *target == keep);
        conflicts
    }

    fn record_solo_activation(&mut self, target: SoloTarget) {
        self.remove_solo_activation(target);
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.solo_activation_order.push((target, seq));
    }

    fn remove_solo_activation(&mut self, target: SoloTarget) {
        self.solo_activation_order.retain(|(t, _)| *t != target);
    }
}

#[cfg(test)]
mod tests;
