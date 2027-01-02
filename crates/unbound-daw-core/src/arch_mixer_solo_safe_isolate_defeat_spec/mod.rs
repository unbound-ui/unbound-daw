use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_CHANNELS: usize = 1024;
const MAX_LINKS: usize = 4096;
const MAX_AUDIT_ENTRIES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u64);

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelKind {
    Audio,
    Instrument,
    Bus,
    FxReturn,
    Master,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoloMode {
    InPlace,
    PreFaderListen,
    AfterFaderListen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteReason {
    None,
    Manual,
    ImplicitBySolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionOrigin {
    ManualLock,
    FxReturnAutoLink,
    MasterInvariant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelDescriptor {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub default_solo_safe: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelState {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub manual_solo: bool,
    pub manual_mute: bool,
    pub solo_safe_locked: bool,
    pub protection_origins: BTreeSet<ProtectionOrigin>,
    pub effective_solo: bool,
    pub effective_mute: bool,
    pub mute_reason: MuteReason,
    pub last_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FxSendLink {
    pub source: ChannelId,
    pub target_return: ChannelId,
    pub pre_fader: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoloClearPolicy {
    ClearManualOnly,
    ClearAllAndResetDefeat,
    ClearWithSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloClearReport {
    pub cleared_channels: BTreeSet<ChannelId>,
    pub preserved_safe_locks: BTreeSet<ChannelId>,
    pub revision: u64,
    pub any_solo_before: bool,
    pub any_solo_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloSnapshot {
    pub manual_solos: BTreeSet<ChannelId>,
    pub manual_mutes: BTreeSet<ChannelId>,
    pub captured_revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoloAuditAction {
    RegisterChannel,
    UnregisterChannel,
    AddFxSendLink,
    RemoveFxSendLink,
    SetFxSendEnabled,
    SetSoloSafe,
    SetSolo,
    SetManualMute,
    SetGlobalDefeat,
    ClearAllSolo,
    RestoreSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloAuditEntry {
    pub revision: u64,
    pub action: SoloAuditAction,
    pub channel_id: Option<ChannelId>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoloSafeError {
    ChannelNotFound {
        channel_id: ChannelId,
    },
    DuplicateChannel {
        channel_id: ChannelId,
    },
    EmptyChannelName {
        channel_id: ChannelId,
    },
    InvalidFxReturnTarget {
        channel_id: ChannelId,
        actual_kind: ChannelKind,
    },
    SelfSendLinkNotAllowed {
        channel_id: ChannelId,
    },
    MasterCannotDisableSoloSafe {
        channel_id: ChannelId,
    },
    SoloSafeLockedCannotSolo {
        channel_id: ChannelId,
    },
    MaxChannelsExceeded {
        limit: usize,
    },
    MaxLinksExceeded {
        limit: usize,
    },
    ChannelStillReferencedByLinks {
        channel_id: ChannelId,
        link_count: usize,
    },
    LinkNotFound {
        source: ChannelId,
        target_return: ChannelId,
    },
    InvalidSnapshotState {
        detail: String,
    },
}

impl fmt::Display for SoloSafeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelNotFound { channel_id } => {
                write!(f, "未找到通道 {}", channel_id)
            }
            Self::DuplicateChannel { channel_id } => {
                write!(f, "通道 {} 已存在，禁止重复注册", channel_id)
            }
            Self::EmptyChannelName { channel_id } => {
                write!(f, "通道 {} 名称不能为空", channel_id)
            }
            Self::InvalidFxReturnTarget {
                channel_id,
                actual_kind,
            } => {
                write!(
                    f,
                    "目标通道 {} 类型为 {:?}，不是有效的效果返回轨",
                    channel_id, actual_kind
                )
            }
            Self::SelfSendLinkNotAllowed { channel_id } => {
                write!(f, "通道 {} 禁止建立指向自身的效果发送联动", channel_id)
            }
            Self::MasterCannotDisableSoloSafe { channel_id } => {
                write!(
                    f,
                    "主总线通道 {} 受不变量保护，禁止解除豁免锁定",
                    channel_id
                )
            }
            Self::SoloSafeLockedCannotSolo { channel_id } => {
                write!(f, "通道 {} 处于豁免锁定状态，禁止开启独奏", channel_id)
            }
            Self::MaxChannelsExceeded { limit } => {
                write!(f, "通道数量已达到上限 {}", limit)
            }
            Self::MaxLinksExceeded { limit } => {
                write!(f, "效果发送联动数量已达到上限 {}", limit)
            }
            Self::ChannelStillReferencedByLinks {
                channel_id,
                link_count,
            } => {
                write!(
                    f,
                    "通道 {} 仍被 {} 条效果发送联动引用，禁止注销",
                    channel_id, link_count
                )
            }
            Self::LinkNotFound {
                source,
                target_return,
            } => {
                write!(
                    f,
                    "未找到从通道 {} 到效果返回轨 {} 的联动关系",
                    source, target_return
                )
            }
            Self::InvalidSnapshotState { detail } => {
                write!(f, "独奏快照状态无效：{}", detail)
            }
        }
    }
}

impl std::error::Error for SoloSafeError {}

#[derive(Debug, Clone)]
pub struct SoloSafeMatrix {
    mode: SoloMode,
    channels: BTreeMap<ChannelId, ChannelState>,
    fx_links: BTreeMap<(ChannelId, ChannelId), FxSendLink>,
    global_solo_defeat: bool,
    last_snapshot: Option<SoloSnapshot>,
    revision: u64,
    audit_log: Vec<SoloAuditEntry>,
}

impl SoloSafeMatrix {
    pub fn new(mode: SoloMode) -> Self {
        Self {
            mode,
            channels: BTreeMap::new(),
            fx_links: BTreeMap::new(),
            global_solo_defeat: false,
            last_snapshot: None,
            revision: 0,
            audit_log: Vec::new(),
        }
    }

    pub fn mode(&self) -> SoloMode {
        self.mode
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn global_solo_defeat(&self) -> bool {
        self.global_solo_defeat
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn link_count(&self) -> usize {
        self.fx_links.len()
    }

    pub fn channel_state(&self, id: ChannelId) -> Option<&ChannelState> {
        self.channels.get(&id)
    }

    pub fn last_snapshot(&self) -> Option<&SoloSnapshot> {
        self.last_snapshot.as_ref()
    }

    pub fn audit_log(&self) -> &[SoloAuditEntry] {
        &self.audit_log
    }

    pub fn register_channel(&mut self, desc: ChannelDescriptor) -> Result<(), SoloSafeError> {
        if self.channels.len() >= MAX_CHANNELS {
            return Err(SoloSafeError::MaxChannelsExceeded {
                limit: MAX_CHANNELS,
            });
        }
        if self.channels.contains_key(&desc.id) {
            return Err(SoloSafeError::DuplicateChannel {
                channel_id: desc.id,
            });
        }
        if desc.name.trim().is_empty() {
            return Err(SoloSafeError::EmptyChannelName {
                channel_id: desc.id,
            });
        }

        let mut origins = BTreeSet::new();
        if desc.kind == ChannelKind::Master {
            origins.insert(ProtectionOrigin::MasterInvariant);
        }
        if desc.default_solo_safe {
            origins.insert(ProtectionOrigin::ManualLock);
        }
        let locked = !origins.is_empty();

        self.bump_revision();
        let state = ChannelState {
            id: desc.id,
            name: desc.name.clone(),
            kind: desc.kind,
            manual_solo: false,
            manual_mute: false,
            solo_safe_locked: locked,
            protection_origins: origins,
            effective_solo: false,
            effective_mute: false,
            mute_reason: MuteReason::None,
            last_revision: self.revision,
        };
        self.channels.insert(desc.id, state);
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::RegisterChannel,
            Some(desc.id),
            format!("注册通道 {}", desc.name),
        );
        Ok(())
    }

    pub fn unregister_channel(&mut self, id: ChannelId) -> Result<(), SoloSafeError> {
        if !self.channels.contains_key(&id) {
            return Err(SoloSafeError::ChannelNotFound { channel_id: id });
        }
        let ref_count = self
            .fx_links
            .values()
            .filter(|link| link.source == id || link.target_return == id)
            .count();
        if ref_count > 0 {
            return Err(SoloSafeError::ChannelStillReferencedByLinks {
                channel_id: id,
                link_count: ref_count,
            });
        }
        self.channels.remove(&id);
        self.bump_revision();
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::UnregisterChannel,
            Some(id),
            format!("注销通道 {}", id),
        );
        Ok(())
    }

    pub fn add_fx_send_link(&mut self, link: FxSendLink) -> Result<(), SoloSafeError> {
        if link.source == link.target_return {
            return Err(SoloSafeError::SelfSendLinkNotAllowed {
                channel_id: link.source,
            });
        }
        if !self.channels.contains_key(&link.source) {
            return Err(SoloSafeError::ChannelNotFound {
                channel_id: link.source,
            });
        }
        let target_kind = self
            .channels
            .get(&link.target_return)
            .map(|c| c.kind)
            .ok_or(SoloSafeError::ChannelNotFound {
                channel_id: link.target_return,
            })?;
        if target_kind != ChannelKind::FxReturn {
            return Err(SoloSafeError::InvalidFxReturnTarget {
                channel_id: link.target_return,
                actual_kind: target_kind,
            });
        }
        let key = (link.source, link.target_return);
        if !self.fx_links.contains_key(&key) && self.fx_links.len() >= MAX_LINKS {
            return Err(SoloSafeError::MaxLinksExceeded { limit: MAX_LINKS });
        }

        self.fx_links.insert(key, link);
        self.bump_revision();
        self.sync_fx_return_protection(link.target_return);
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::AddFxSendLink,
            Some(link.target_return),
            format!("建立发送联动 {} -> {}", link.source, link.target_return),
        );
        Ok(())
    }

    pub fn set_fx_send_enabled(
        &mut self,
        source: ChannelId,
        target_return: ChannelId,
        enabled: bool,
    ) -> Result<(), SoloSafeError> {
        let key = (source, target_return);
        let link = self
            .fx_links
            .get_mut(&key)
            .ok_or(SoloSafeError::LinkNotFound {
                source,
                target_return,
            })?;
        link.enabled = enabled;
        self.bump_revision();
        self.sync_fx_return_protection(target_return);
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::SetFxSendEnabled,
            Some(target_return),
            format!("更新联动状态 {} -> {} = {}", source, target_return, enabled),
        );
        Ok(())
    }

    pub fn remove_fx_send_link(
        &mut self,
        source: ChannelId,
        target_return: ChannelId,
    ) -> Result<(), SoloSafeError> {
        let key = (source, target_return);
        if self.fx_links.remove(&key).is_none() {
            return Err(SoloSafeError::LinkNotFound {
                source,
                target_return,
            });
        }
        self.bump_revision();
        self.sync_fx_return_protection(target_return);
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::RemoveFxSendLink,
            Some(target_return),
            format!("移除发送联动 {} -> {}", source, target_return),
        );
        Ok(())
    }

    pub fn set_solo_safe(&mut self, id: ChannelId, locked: bool) -> Result<(), SoloSafeError> {
        let channel = self
            .channels
            .get_mut(&id)
            .ok_or(SoloSafeError::ChannelNotFound { channel_id: id })?;
        if !locked && channel.kind == ChannelKind::Master {
            return Err(SoloSafeError::MasterCannotDisableSoloSafe { channel_id: id });
        }

        if locked {
            channel
                .protection_origins
                .insert(ProtectionOrigin::ManualLock);
            channel.manual_solo = false;
        } else {
            channel
                .protection_origins
                .remove(&ProtectionOrigin::ManualLock);
        }
        channel.solo_safe_locked = !channel.protection_origins.is_empty();

        self.bump_revision();
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.last_revision = self.revision;
        }
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::SetSoloSafe,
            Some(id),
            format!("设置通道 {} 手动豁免锁定 = {}", id, locked),
        );
        Ok(())
    }

    pub fn set_solo(&mut self, id: ChannelId, active: bool) -> Result<(), SoloSafeError> {
        let channel = self
            .channels
            .get_mut(&id)
            .ok_or(SoloSafeError::ChannelNotFound { channel_id: id })?;
        if active && channel.solo_safe_locked {
            return Err(SoloSafeError::SoloSafeLockedCannotSolo { channel_id: id });
        }
        channel.manual_solo = active;
        self.bump_revision();
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.last_revision = self.revision;
        }
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::SetSolo,
            Some(id),
            format!("设置通道 {} 独奏 = {}", id, active),
        );
        Ok(())
    }

    pub fn set_manual_mute(&mut self, id: ChannelId, muted: bool) -> Result<(), SoloSafeError> {
        let channel = self
            .channels
            .get_mut(&id)
            .ok_or(SoloSafeError::ChannelNotFound { channel_id: id })?;
        channel.manual_mute = muted;
        self.bump_revision();
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.last_revision = self.revision;
        }
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::SetManualMute,
            Some(id),
            format!("设置通道 {} 手动静音 = {}", id, muted),
        );
        Ok(())
    }

    pub fn set_global_solo_defeat(&mut self, defeat: bool) -> Result<(), SoloSafeError> {
        self.global_solo_defeat = defeat;
        self.bump_revision();
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::SetGlobalDefeat,
            None,
            format!("设置全局独奏压制 = {}", defeat),
        );
        Ok(())
    }

    pub fn take_solo_snapshot(&mut self) -> SoloSnapshot {
        let manual_solos = self
            .channels
            .values()
            .filter(|c| c.manual_solo)
            .map(|c| c.id)
            .collect();
        let manual_mutes = self
            .channels
            .values()
            .filter(|c| c.manual_mute)
            .map(|c| c.id)
            .collect();
        let snap = SoloSnapshot {
            manual_solos,
            manual_mutes,
            captured_revision: self.revision,
        };
        self.last_snapshot = Some(snap.clone());
        snap
    }

    pub fn restore_solo_snapshot(&mut self, snapshot: &SoloSnapshot) -> Result<(), SoloSafeError> {
        for &id in snapshot
            .manual_solos
            .iter()
            .chain(snapshot.manual_mutes.iter())
        {
            if !self.channels.contains_key(&id) {
                return Err(SoloSafeError::ChannelNotFound { channel_id: id });
            }
        }
        for &id in &snapshot.manual_solos {
            if let Some(ch) = self.channels.get(&id)
                && ch.solo_safe_locked
            {
                return Err(SoloSafeError::InvalidSnapshotState {
                    detail: format!("快照试图独奏已豁免锁定的通道 {}", id),
                });
            }
        }

        self.bump_revision();
        for ch in self.channels.values_mut() {
            ch.manual_solo = snapshot.manual_solos.contains(&ch.id);
            ch.manual_mute = snapshot.manual_mutes.contains(&ch.id);
            ch.last_revision = self.revision;
        }
        self.recompute_effective_states();
        self.record_audit(
            SoloAuditAction::RestoreSnapshot,
            None,
            format!("恢复独奏快照，源自修订号 {}", snapshot.captured_revision),
        );
        Ok(())
    }

    pub fn clear_all_solo(&mut self, policy: SoloClearPolicy) -> SoloClearReport {
        if policy == SoloClearPolicy::ClearWithSnapshot {
            let _ = self.take_solo_snapshot();
        }
        let any_solo_before = self.is_any_solo_active();
        let mut cleared_channels = BTreeSet::new();
        let mut preserved_safe_locks = BTreeSet::new();

        self.bump_revision();
        for ch in self.channels.values_mut() {
            if ch.manual_solo {
                ch.manual_solo = false;
                cleared_channels.insert(ch.id);
                ch.last_revision = self.revision;
            }
            if ch.solo_safe_locked {
                preserved_safe_locks.insert(ch.id);
            }
        }
        if policy == SoloClearPolicy::ClearAllAndResetDefeat {
            self.global_solo_defeat = false;
        }
        self.recompute_effective_states();
        let any_solo_after = self.is_any_solo_active();
        self.record_audit(
            SoloAuditAction::ClearAllSolo,
            None,
            format!("全局清除独奏，清除通道数 {}", cleared_channels.len()),
        );

        SoloClearReport {
            cleared_channels,
            preserved_safe_locks,
            revision: self.revision,
            any_solo_before,
            any_solo_after,
        }
    }

    pub fn active_solo_count(&self) -> usize {
        self.channels.values().filter(|c| c.effective_solo).count()
    }

    pub fn is_any_solo_active(&self) -> bool {
        self.active_solo_count() > 0
    }

    pub fn is_channel_audible(&self, id: ChannelId) -> Result<bool, SoloSafeError> {
        let ch = self
            .channels
            .get(&id)
            .ok_or(SoloSafeError::ChannelNotFound { channel_id: id })?;
        Ok(!ch.effective_mute)
    }

    pub fn protected_fx_returns(&self) -> BTreeSet<ChannelId> {
        self.channels
            .values()
            .filter(|c| {
                c.kind == ChannelKind::FxReturn
                    && c.protection_origins
                        .contains(&ProtectionOrigin::FxReturnAutoLink)
            })
            .map(|c| c.id)
            .collect()
    }

    fn sync_fx_return_protection(&mut self, target_return: ChannelId) {
        let has_enabled_link = self
            .fx_links
            .values()
            .any(|link| link.target_return == target_return && link.enabled);
        if let Some(ch) = self.channels.get_mut(&target_return) {
            if has_enabled_link {
                ch.protection_origins
                    .insert(ProtectionOrigin::FxReturnAutoLink);
                ch.manual_solo = false;
            } else {
                ch.protection_origins
                    .remove(&ProtectionOrigin::FxReturnAutoLink);
            }
            ch.solo_safe_locked = !ch.protection_origins.is_empty();
            ch.last_revision = self.revision;
        }
    }

    fn recompute_effective_states(&mut self) {
        let any_effective_solo = !self.global_solo_defeat
            && self
                .channels
                .values()
                .any(|c| c.manual_solo && !c.solo_safe_locked);

        for ch in self.channels.values_mut() {
            ch.effective_solo = !self.global_solo_defeat && ch.manual_solo && !ch.solo_safe_locked;
            if ch.manual_mute {
                ch.effective_mute = true;
                ch.mute_reason = MuteReason::Manual;
            } else if any_effective_solo {
                if ch.effective_solo || ch.solo_safe_locked {
                    ch.effective_mute = false;
                    ch.mute_reason = MuteReason::None;
                } else {
                    ch.effective_mute = true;
                    ch.mute_reason = MuteReason::ImplicitBySolo;
                }
            } else {
                ch.effective_mute = false;
                ch.mute_reason = MuteReason::None;
            }
        }
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn record_audit(
        &mut self,
        action: SoloAuditAction,
        channel_id: Option<ChannelId>,
        detail: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            let _ = self.audit_log.remove(0);
        }
        self.audit_log.push(SoloAuditEntry {
            revision: self.revision,
            action,
            channel_id,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
