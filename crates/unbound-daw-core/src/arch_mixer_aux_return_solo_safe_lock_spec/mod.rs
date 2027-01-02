use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct ChannelId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct BusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelKind {
    AudioTrack,
    InstrumentTrack,
    AuxReturn,
    SubgroupBus,
    VcaMaster,
    MasterBus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloMode {
    SoloInPlace,
    SoloPfl,
    SoloAfl,
    ExclusiveSolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SoloSafePolicy {
    Unlocked,
    ManualLock,
    AutoAuxLock,
    SystemProtected,
}

impl SoloSafePolicy {
    pub fn is_locked(self) -> bool {
        matches!(
            self,
            Self::ManualLock | Self::AutoAuxLock | Self::SystemProtected
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SendTapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CascadeRule {
    MuteWhenAnyUnprotected,
    PropagateUpstreamSolo,
    PreserveWetReturn,
    ForcePassThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EffectiveAudioState {
    Audible,
    MutedByUser,
    MutedBySolo,
    SoloedDirect,
    SoloedByCascade,
    SafePassThrough,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SoloSafeError {
    EmptyGraph,
    DuplicateChannel(u64),
    UnknownChannel(u64),
    DuplicateBus(u64),
    UnknownBus(u64),
    InvalidBusParent { child: u64, parent: u64 },
    BusCycleDetected(u64),
    DuplicateSend { source: u64, target: u64 },
    InvalidSendTarget(u64),
    InvalidSendLevel(f64),
    SystemProtectedCannotUnlock(u64),
    AutoLockConflict(u64),
    MasterCannotBeMutedBySolo(u64),
}

impl fmt::Display for SoloSafeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraph => write!(f, "混音器拓扑图为空，无法执行防静音评估"),
            Self::DuplicateChannel(id) => write!(f, "存在重复的通道标识: {}", id),
            Self::UnknownChannel(id) => write!(f, "未找到指定的通道标识: {}", id),
            Self::DuplicateBus(id) => write!(f, "存在重复的母线标识: {}", id),
            Self::UnknownBus(id) => write!(f, "未找到指定的母线标识: {}", id),
            Self::InvalidBusParent { child, parent } => {
                write!(f, "母线 {} 引用了不存在的上级母线 {}", child, parent)
            }
            Self::BusCycleDetected(id) => write!(f, "检测到母线级联环路，涉及母线标识: {}", id),
            Self::DuplicateSend { source, target } => {
                write!(
                    f,
                    "存在重复的辅助发送连接: 源 {} -> 目标 {}",
                    source, target
                )
            }
            Self::InvalidSendTarget(id) => {
                write!(f, "辅助发送目标通道 {} 不是有效的辅助返回轨", id)
            }
            Self::InvalidSendLevel(level) => {
                write!(f, "辅助发送电平数值非法（非有限浮点数）: {}", level)
            }
            Self::SystemProtectedCannotUnlock(id) => {
                write!(f, "目标 {} 处于系统级保护锁定状态，禁止解除", id)
            }
            Self::AutoLockConflict(id) => {
                write!(f, "通道 {} 并非辅助返回轨，禁止应用自动辅助锁定策略", id)
            }
            Self::MasterCannotBeMutedBySolo(id) => {
                write!(f, "主母线 {} 不允许因独奏机制被静音", id)
            }
        }
    }
}

impl std::error::Error for SoloSafeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AuxSendEdge {
    pub source: ChannelId,
    pub target: ChannelId,
    pub tap_point: SendTapPoint,
    pub enabled: bool,
    pub level_db: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelNode {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub parent_bus: Option<BusId>,
    pub user_muted: bool,
    pub user_soloed: bool,
    pub solo_safe: SoloSafePolicy,
    pub is_wet_return: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusNode {
    pub id: BusId,
    pub name: String,
    pub parent_bus: Option<BusId>,
    pub solo_safe: SoloSafePolicy,
    pub cascade_rule: CascadeRule,
    pub user_muted: bool,
    pub user_soloed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationEntry {
    pub channel_id: ChannelId,
    pub state: EffectiveAudioState,
    pub is_audible: bool,
    pub safe_lock_active: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusEvaluationEntry {
    pub bus_id: BusId,
    pub state: EffectiveAudioState,
    pub is_audible: bool,
    pub safe_lock_active: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationReport {
    pub solo_active: bool,
    pub solo_mode: SoloMode,
    pub channels: BTreeMap<ChannelId, EvaluationEntry>,
    pub buses: BTreeMap<BusId, BusEvaluationEntry>,
    pub active_aux_locks: BTreeSet<ChannelId>,
    pub cascaded_buses: BTreeSet<BusId>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct MixerGraph {
    pub solo_mode: SoloMode,
    pub channels: BTreeMap<ChannelId, ChannelNode>,
    pub buses: BTreeMap<BusId, BusNode>,
    pub sends: Vec<AuxSendEdge>,
}

impl MixerGraph {
    pub fn new(solo_mode: SoloMode) -> Self {
        Self {
            solo_mode,
            channels: BTreeMap::new(),
            buses: BTreeMap::new(),
            sends: Vec::new(),
        }
    }

    pub fn add_bus(&mut self, bus: BusNode) -> Result<(), SoloSafeError> {
        if self.buses.contains_key(&bus.id) {
            return Err(SoloSafeError::DuplicateBus(bus.id.0));
        }
        self.buses.insert(bus.id, bus);
        Ok(())
    }

    pub fn add_channel(&mut self, channel: ChannelNode) -> Result<(), SoloSafeError> {
        if self.channels.contains_key(&channel.id) {
            return Err(SoloSafeError::DuplicateChannel(channel.id.0));
        }
        if channel.solo_safe == SoloSafePolicy::AutoAuxLock
            && channel.kind != ChannelKind::AuxReturn
        {
            return Err(SoloSafeError::AutoLockConflict(channel.id.0));
        }
        self.channels.insert(channel.id, channel);
        Ok(())
    }

    pub fn add_send(&mut self, edge: AuxSendEdge) -> Result<(), SoloSafeError> {
        if !edge.level_db.is_finite() {
            return Err(SoloSafeError::InvalidSendLevel(edge.level_db));
        }
        if !self.channels.contains_key(&edge.source) {
            return Err(SoloSafeError::UnknownChannel(edge.source.0));
        }
        let target_node = self
            .channels
            .get(&edge.target)
            .ok_or(SoloSafeError::UnknownChannel(edge.target.0))?;
        if target_node.kind != ChannelKind::AuxReturn {
            return Err(SoloSafeError::InvalidSendTarget(edge.target.0));
        }
        let duplicate = self
            .sends
            .iter()
            .any(|s| s.source == edge.source && s.target == edge.target);
        if duplicate {
            return Err(SoloSafeError::DuplicateSend {
                source: edge.source.0,
                target: edge.target.0,
            });
        }
        self.sends.push(edge);
        Ok(())
    }

    pub fn set_channel_solo_safe(
        &mut self,
        id: ChannelId,
        policy: SoloSafePolicy,
    ) -> Result<(), SoloSafeError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(SoloSafeError::UnknownChannel(id.0))?;
        if ch.solo_safe == SoloSafePolicy::SystemProtected
            && policy != SoloSafePolicy::SystemProtected
        {
            return Err(SoloSafeError::SystemProtectedCannotUnlock(id.0));
        }
        if policy == SoloSafePolicy::AutoAuxLock && ch.kind != ChannelKind::AuxReturn {
            return Err(SoloSafeError::AutoLockConflict(id.0));
        }
        ch.solo_safe = policy;
        Ok(())
    }

    pub fn set_bus_solo_safe(
        &mut self,
        id: BusId,
        policy: SoloSafePolicy,
    ) -> Result<(), SoloSafeError> {
        let bus = self
            .buses
            .get_mut(&id)
            .ok_or(SoloSafeError::UnknownBus(id.0))?;
        if bus.solo_safe == SoloSafePolicy::SystemProtected
            && policy != SoloSafePolicy::SystemProtected
        {
            return Err(SoloSafeError::SystemProtectedCannotUnlock(id.0));
        }
        bus.solo_safe = policy;
        Ok(())
    }

    pub fn toggle_channel_solo(&mut self, id: ChannelId, solo: bool) -> Result<(), SoloSafeError> {
        if !self.channels.contains_key(&id) {
            return Err(SoloSafeError::UnknownChannel(id.0));
        }
        if solo && self.solo_mode == SoloMode::ExclusiveSolo {
            for ch in self.channels.values_mut() {
                ch.user_soloed = false;
            }
            for bus in self.buses.values_mut() {
                bus.user_soloed = false;
            }
        }
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.user_soloed = solo;
        }
        Ok(())
    }

    pub fn toggle_bus_solo(&mut self, id: BusId, solo: bool) -> Result<(), SoloSafeError> {
        if !self.buses.contains_key(&id) {
            return Err(SoloSafeError::UnknownBus(id.0));
        }
        if solo && self.solo_mode == SoloMode::ExclusiveSolo {
            for ch in self.channels.values_mut() {
                ch.user_soloed = false;
            }
            for bus in self.buses.values_mut() {
                bus.user_soloed = false;
            }
        }
        if let Some(bus) = self.buses.get_mut(&id) {
            bus.user_soloed = solo;
        }
        Ok(())
    }

    pub fn lock_all_aux_returns(&mut self) -> usize {
        let mut changed = 0usize;
        for ch in self.channels.values_mut() {
            if ch.kind == ChannelKind::AuxReturn && ch.solo_safe == SoloSafePolicy::Unlocked {
                ch.solo_safe = SoloSafePolicy::AutoAuxLock;
                changed += 1;
            }
        }
        changed
    }

    pub fn unlock_manual_aux_returns(&mut self) -> usize {
        let mut changed = 0usize;
        for ch in self.channels.values_mut() {
            if ch.kind == ChannelKind::AuxReturn && ch.solo_safe == SoloSafePolicy::ManualLock {
                ch.solo_safe = SoloSafePolicy::Unlocked;
                changed += 1;
            }
        }
        changed
    }

    pub fn validate(&self) -> Result<(), SoloSafeError> {
        if self.channels.is_empty() && self.buses.is_empty() {
            return Err(SoloSafeError::EmptyGraph);
        }
        for bus in self.buses.values() {
            if let Some(parent_id) = bus.parent_bus {
                if !self.buses.contains_key(&parent_id) {
                    return Err(SoloSafeError::InvalidBusParent {
                        child: bus.id.0,
                        parent: parent_id.0,
                    });
                }
            }
        }
        let mut visit_state: BTreeMap<BusId, u8> = BTreeMap::new();
        for bus_id in self.buses.keys().copied() {
            let mut cursor = Some(bus_id);
            let mut chain: BTreeSet<BusId> = BTreeSet::new();
            while let Some(cur) = cursor {
                if visit_state.get(&cur).copied() == Some(2) {
                    break;
                }
                if chain.contains(&cur) {
                    return Err(SoloSafeError::BusCycleDetected(cur.0));
                }
                chain.insert(cur);
                cursor = self.buses.get(&cur).and_then(|b| b.parent_bus);
            }
            for visited in chain {
                visit_state.insert(visited, 2);
            }
        }
        for ch in self.channels.values() {
            if let Some(parent_id) = ch.parent_bus {
                if !self.buses.contains_key(&parent_id) {
                    return Err(SoloSafeError::UnknownBus(parent_id.0));
                }
            }
            if ch.kind == ChannelKind::MasterBus && !ch.solo_safe.is_locked() {
                return Err(SoloSafeError::MasterCannotBeMutedBySolo(ch.id.0));
            }
            if ch.solo_safe == SoloSafePolicy::AutoAuxLock && ch.kind != ChannelKind::AuxReturn {
                return Err(SoloSafeError::AutoLockConflict(ch.id.0));
            }
        }
        for edge in &self.sends {
            if !edge.level_db.is_finite() {
                return Err(SoloSafeError::InvalidSendLevel(edge.level_db));
            }
            if !self.channels.contains_key(&edge.source) {
                return Err(SoloSafeError::UnknownChannel(edge.source.0));
            }
            match self.channels.get(&edge.target) {
                None => return Err(SoloSafeError::UnknownChannel(edge.target.0)),
                Some(t) if t.kind != ChannelKind::AuxReturn => {
                    return Err(SoloSafeError::InvalidSendTarget(edge.target.0));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    pub fn evaluate(&self) -> Result<EvaluationReport, SoloSafeError> {
        self.validate()?;

        let solo_active = self.channels.values().any(|c| c.user_soloed)
            || self.buses.values().any(|b| b.user_soloed);

        let mut cascaded_buses: BTreeSet<BusId> = BTreeSet::new();
        for ch in self.channels.values() {
            if ch.user_soloed {
                let mut cursor = ch.parent_bus;
                while let Some(bid) = cursor {
                    cascaded_buses.insert(bid);
                    cursor = self.buses.get(&bid).and_then(|b| b.parent_bus);
                }
            }
        }
        for bus in self.buses.values() {
            if bus.user_soloed && bus.cascade_rule == CascadeRule::PropagateUpstreamSolo {
                let mut cursor = bus.parent_bus;
                while let Some(bid) = cursor {
                    cascaded_buses.insert(bid);
                    cursor = self.buses.get(&bid).and_then(|b| b.parent_bus);
                }
            }
        }

        let mut active_aux_locks: BTreeSet<ChannelId> = BTreeSet::new();
        let mut bus_entries: BTreeMap<BusId, BusEvaluationEntry> = BTreeMap::new();
        for (bid, bus) in &self.buses {
            let safe_active = bus.solo_safe.is_locked();
            let (state, is_audible, reason) = if bus.user_soloed {
                (
                    EffectiveAudioState::SoloedDirect,
                    true,
                    "母线处于直接独奏状态".to_string(),
                )
            } else if !solo_active {
                if bus.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "母线被用户手动静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::Audible,
                        true,
                        "全局无独奏激活，母线正常发声".to_string(),
                    )
                }
            } else if cascaded_buses.contains(bid) {
                if bus.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "母线虽受级联独奏影响，但被用户静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::SoloedByCascade,
                        true,
                        "下游通道独奏向上游母线级联放行".to_string(),
                    )
                }
            } else if bus.cascade_rule == CascadeRule::ForcePassThrough || safe_active {
                if bus.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "母线已启用防静音锁定，但保持用户静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::SafePassThrough,
                        true,
                        "母线受防静音锁定或强制直通规则保护".to_string(),
                    )
                }
            } else {
                (
                    EffectiveAudioState::MutedBySolo,
                    false,
                    "全局独奏激活且母线未锁定，已被独奏静音".to_string(),
                )
            };
            bus_entries.insert(
                *bid,
                BusEvaluationEntry {
                    bus_id: *bid,
                    state,
                    is_audible,
                    safe_lock_active: safe_active,
                    reason: reason.to_string(),
                },
            );
        }

        let mut fed_aux_from_solo: BTreeSet<ChannelId> = BTreeSet::new();
        for edge in &self.sends {
            if !edge.enabled {
                continue;
            }
            if let Some(src) = self.channels.get(&edge.source) {
                let feeds_during_solo = match edge.tap_point {
                    SendTapPoint::PreFader => {
                        src.user_soloed || (!solo_active && src.is_wet_return)
                    }
                    SendTapPoint::PostFader | SendTapPoint::PostPan => src.user_soloed,
                };
                if feeds_during_solo {
                    fed_aux_from_solo.insert(edge.target);
                }
            }
        }

        let mut channel_entries: BTreeMap<ChannelId, EvaluationEntry> = BTreeMap::new();
        for (cid, ch) in &self.channels {
            let safe_active = ch.solo_safe.is_locked();
            let is_master = ch.kind == ChannelKind::MasterBus;
            let fed_wet = ch.kind == ChannelKind::AuxReturn
                && (ch.is_wet_return || fed_aux_from_solo.contains(cid))
                && fed_aux_from_solo.contains(cid);
            let parent_solo_muted = ch
                .parent_bus
                .and_then(|bid| bus_entries.get(&bid))
                .is_some_and(|b| b.state == EffectiveAudioState::MutedBySolo);

            let (state, is_audible, reason) = if ch.user_soloed {
                (
                    EffectiveAudioState::SoloedDirect,
                    true,
                    "通道处于直接独奏状态".to_string(),
                )
            } else if is_master {
                if ch.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "主母线被用户手动静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::SafePassThrough,
                        true,
                        "主母线受系统保护，始终保持放行".to_string(),
                    )
                }
            } else if !solo_active {
                if ch.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "通道被用户手动静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::Audible,
                        true,
                        "全局无独奏激活，通道正常发声".to_string(),
                    )
                }
            } else if ch.kind == ChannelKind::AuxReturn && (safe_active || fed_wet) {
                active_aux_locks.insert(*cid);
                if ch.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "辅助返回轨已防静音锁定，但保持用户静音".to_string(),
                    )
                } else if safe_active {
                    (
                        EffectiveAudioState::SafePassThrough,
                        true,
                        "辅助返回轨处于 Solo Safe 锁定状态，保持放行".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::SafePassThrough,
                        true,
                        "辅助返回轨接收到来自独奏源的湿声发送，自动保持放行".to_string(),
                    )
                }
            } else if safe_active && !parent_solo_muted {
                if ch.user_muted {
                    (
                        EffectiveAudioState::MutedByUser,
                        false,
                        "通道已启用防静音锁定，但保持用户静音".to_string(),
                    )
                } else {
                    (
                        EffectiveAudioState::SafePassThrough,
                        true,
                        "通道处于防静音锁定状态，保持放行".to_string(),
                    )
                }
            } else {
                (
                    EffectiveAudioState::MutedBySolo,
                    false,
                    "全局独奏激活且通道未锁定，已被独奏静音".to_string(),
                )
            };

            channel_entries.insert(
                *cid,
                EvaluationEntry {
                    channel_id: *cid,
                    state,
                    is_audible,
                    safe_lock_active: safe_active || active_aux_locks.contains(cid),
                    reason,
                },
            );
        }

        let audible_count = channel_entries.values().filter(|e| e.is_audible).count();
        let summary_zh = format!(
            "独奏激活={}, 通道总数={}, 可听通道={}, 辅助返回保护数={}, 级联母线数={}",
            if solo_active { "是" } else { "否" },
            channel_entries.len(),
            audible_count,
            active_aux_locks.len(),
            cascaded_buses.len()
        );

        Ok(EvaluationReport {
            solo_active,
            solo_mode: self.solo_mode,
            channels: channel_entries,
            buses: bus_entries,
            active_aux_locks,
            cascaded_buses,
            summary_zh,
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mix = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h ^= u64::from(*b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        mix(&mut hash, &[self.solo_mode as u8]);
        for (id, ch) in &self.channels {
            mix(&mut hash, &id.0.to_le_bytes());
            mix(&mut hash, &[ch.kind as u8, ch.solo_safe as u8]);
            mix(
                &mut hash,
                &[u8::from(ch.user_muted), u8::from(ch.user_soloed)],
            );
            if let Some(pid) = ch.parent_bus {
                mix(&mut hash, &pid.0.to_le_bytes());
            }
        }
        for (id, bus) in &self.buses {
            mix(&mut hash, &id.0.to_le_bytes());
            mix(&mut hash, &[bus.solo_safe as u8, bus.cascade_rule as u8]);
            mix(
                &mut hash,
                &[u8::from(bus.user_muted), u8::from(bus.user_soloed)],
            );
        }
        hash
    }
}

#[cfg(test)]
mod tests;
