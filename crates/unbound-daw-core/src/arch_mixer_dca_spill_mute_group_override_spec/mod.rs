use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_CHANNELS: usize = 512;
const DEFAULT_MAX_RESTORE_DEPTH: usize = 16;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverrideLayer {
    ManualChannel,
    MuteGroup,
    DcaGroup,
    SpillOverride,
    HardMuteEmergency,
}

impl OverrideLayer {
    pub fn priority(self) -> u8 {
        match self {
            Self::ManualChannel => 10,
            Self::MuteGroup => 20,
            Self::DcaGroup => 30,
            Self::SpillOverride => 40,
            Self::HardMuteEmergency => 50,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ManualChannel => "通道手动静音",
            Self::MuteGroup => "静音组",
            Self::DcaGroup => "DCA 编组",
            Self::SpillOverride => "DCA 展开覆盖",
            Self::HardMuteEmergency => "紧急硬静音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMuteSafePolicy {
    None,
    IgnoreMuteGroups,
    IgnoreDcaGroups,
    IgnoreGroupAndDca,
    FullSafeExceptEmergency,
}

impl ChannelMuteSafePolicy {
    pub fn blocks_layer(self, layer: OverrideLayer) -> bool {
        match self {
            Self::None => false,
            Self::IgnoreMuteGroups => matches!(layer, OverrideLayer::MuteGroup),
            Self::IgnoreDcaGroups => matches!(layer, OverrideLayer::DcaGroup),
            Self::IgnoreGroupAndDca => {
                matches!(layer, OverrideLayer::MuteGroup | OverrideLayer::DcaGroup)
            }
            Self::FullSafeExceptEmergency => matches!(
                layer,
                OverrideLayer::MuteGroup | OverrideLayer::DcaGroup | OverrideLayer::SpillOverride
            ),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "未启用安全隔离",
            Self::IgnoreMuteGroups => "忽略静音组",
            Self::IgnoreDcaGroups => "忽略 DCA 编组",
            Self::IgnoreGroupAndDca => "忽略静音组与 DCA 编组",
            Self::FullSafeExceptEmergency => "全安全隔离（紧急硬静音除外）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillMode {
    Inactive,
    Additive,
    ExclusiveSoloLike,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionReason {
    ManualToggle,
    MuteGroupToggle,
    DcaGroupToggle,
    SpillEngaged,
    SpillReleased,
    EmergencyToggle,
    SafePolicyChanged,
    LinkedRestoreApplied,
    BatchRecall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRestoreSnapshot {
    pub previous_manual_muted: bool,
    pub captured_effective_muted: bool,
    pub captured_epoch: u64,
    pub captured_by_layer: OverrideLayer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMuteNode {
    pub id: u32,
    pub name: String,
    pub safe_policy: ChannelMuteSafePolicy,
    pub manual_muted: bool,
    pub mute_groups: BTreeSet<u32>,
    pub dca_groups: BTreeSet<u32>,
    pub hard_muted: bool,
    pub effective_muted: bool,
    pub winning_layer: Option<OverrideLayer>,
    pub safe_suppressed_layers: BTreeSet<OverrideLayer>,
    pub restore_stack: Vec<ChannelRestoreSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupState {
    pub id: u32,
    pub name: String,
    pub muted: bool,
    pub member_ids: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpillSession {
    pub dca_id: u32,
    pub mode: SpillMode,
    pub active_members: BTreeSet<u32>,
    pub started_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionDecision {
    pub channel_id: u32,
    pub effective_muted: bool,
    pub winning_layer: Option<OverrideLayer>,
    pub suppressed_by_safe: BTreeSet<OverrideLayer>,
    pub active_sources: BTreeSet<OverrideLayer>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub epoch: u64,
    pub channel_id: u32,
    pub previous_muted: bool,
    pub new_muted: bool,
    pub winning_layer: Option<OverrideLayer>,
    pub reason: TransitionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    pub restored_channels: BTreeSet<u32>,
    pub skipped_safe_channels: BTreeSet<u32>,
    pub skipped_emergency_channels: BTreeSet<u32>,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverrideSpecError {
    DuplicateChannel(u32),
    UnknownChannel(u32),
    DuplicateMuteGroup(u32),
    UnknownMuteGroup(u32),
    DuplicateDcaGroup(u32),
    UnknownDcaGroup(u32),
    InvalidName(String),
    SpillAlreadyActive(u32),
    NoActiveSpill,
    InvalidSpillMode,
    EmptyRestoreStack(u32),
    CapacityExceeded { kind: String, limit: usize },
    EmergencyLockActive(u32),
}

impl fmt::Display for OverrideSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateChannel(id) => write!(f, "通道编号 {id} 已存在"),
            Self::UnknownChannel(id) => write!(f, "未找到通道编号 {id}"),
            Self::DuplicateMuteGroup(id) => write!(f, "静音组编号 {id} 已存在"),
            Self::UnknownMuteGroup(id) => write!(f, "未找到静音组编号 {id}"),
            Self::DuplicateDcaGroup(id) => write!(f, "DCA 编组编号 {id} 已存在"),
            Self::UnknownDcaGroup(id) => write!(f, "未找到 DCA 编组编号 {id}"),
            Self::InvalidName(name) => write!(f, "名称非法或为空：{name}"),
            Self::SpillAlreadyActive(id) => write!(f, "DCA 编组 {id} 的展开覆盖会话仍在激活中"),
            Self::NoActiveSpill => write!(f, "当前没有正在激活的 DCA 展开覆盖会话"),
            Self::InvalidSpillMode => write!(f, "不能使用未激活模式开启 DCA 展开覆盖"),
            Self::EmptyRestoreStack(id) => write!(f, "通道 {id} 的联动恢复快照栈为空"),
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{kind} 数量超过上限 {limit}")
            }
            Self::EmergencyLockActive(id) => {
                write!(f, "通道 {id} 处于紧急硬静音锁定状态，无法执行常规恢复")
            }
        }
    }
}

impl std::error::Error for OverrideSpecError {}

#[derive(Debug, Clone)]
pub struct MixerMuteOverrideStateMachine {
    channels: BTreeMap<u32, ChannelMuteNode>,
    mute_groups: BTreeMap<u32, GroupState>,
    dca_groups: BTreeMap<u32, GroupState>,
    active_spill: Option<SpillSession>,
    epoch: u64,
    audit_log: Vec<AuditEntry>,
    max_channels: usize,
    max_restore_depth: usize,
    max_audit_entries: usize,
}

impl Default for MixerMuteOverrideStateMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl MixerMuteOverrideStateMachine {
    pub fn new() -> Self {
        Self::with_limits(
            DEFAULT_MAX_CHANNELS,
            DEFAULT_MAX_RESTORE_DEPTH,
            DEFAULT_MAX_AUDIT_ENTRIES,
        )
    }

    pub fn with_limits(
        max_channels: usize,
        max_restore_depth: usize,
        max_audit_entries: usize,
    ) -> Self {
        Self {
            channels: BTreeMap::new(),
            mute_groups: BTreeMap::new(),
            dca_groups: BTreeMap::new(),
            active_spill: None,
            epoch: 0,
            audit_log: Vec::new(),
            max_channels,
            max_restore_depth,
            max_audit_entries,
        }
    }

    pub fn register_channel(
        &mut self,
        id: u32,
        name: &str,
        safe_policy: ChannelMuteSafePolicy,
    ) -> Result<(), OverrideSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OverrideSpecError::InvalidName(name.to_owned()));
        }
        if self.channels.contains_key(&id) {
            return Err(OverrideSpecError::DuplicateChannel(id));
        }
        if self.channels.len() >= self.max_channels {
            return Err(OverrideSpecError::CapacityExceeded {
                kind: "通道".to_owned(),
                limit: self.max_channels,
            });
        }
        self.channels.insert(
            id,
            ChannelMuteNode {
                id,
                name: trimmed.to_owned(),
                safe_policy,
                manual_muted: false,
                mute_groups: BTreeSet::new(),
                dca_groups: BTreeSet::new(),
                hard_muted: false,
                effective_muted: false,
                winning_layer: None,
                safe_suppressed_layers: BTreeSet::new(),
                restore_stack: Vec::new(),
            },
        );
        Ok(())
    }

    pub fn register_mute_group(&mut self, id: u32, name: &str) -> Result<(), OverrideSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OverrideSpecError::InvalidName(name.to_owned()));
        }
        if self.mute_groups.contains_key(&id) {
            return Err(OverrideSpecError::DuplicateMuteGroup(id));
        }
        self.mute_groups.insert(
            id,
            GroupState {
                id,
                name: trimmed.to_owned(),
                muted: false,
                member_ids: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn register_dca_group(&mut self, id: u32, name: &str) -> Result<(), OverrideSpecError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(OverrideSpecError::InvalidName(name.to_owned()));
        }
        if self.dca_groups.contains_key(&id) {
            return Err(OverrideSpecError::DuplicateDcaGroup(id));
        }
        self.dca_groups.insert(
            id,
            GroupState {
                id,
                name: trimmed.to_owned(),
                muted: false,
                member_ids: BTreeSet::new(),
            },
        );
        Ok(())
    }

    pub fn assign_channel_to_mute_group(
        &mut self,
        channel_id: u32,
        group_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(OverrideSpecError::UnknownChannel(channel_id));
        }
        let group = self
            .mute_groups
            .get_mut(&group_id)
            .ok_or(OverrideSpecError::UnknownMuteGroup(group_id))?;
        group.member_ids.insert(channel_id);
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.mute_groups.insert(group_id);
        }
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::MuteGroupToggle)
    }

    pub fn remove_channel_from_mute_group(
        &mut self,
        channel_id: u32,
        group_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(OverrideSpecError::UnknownChannel(channel_id));
        }
        let group = self
            .mute_groups
            .get_mut(&group_id)
            .ok_or(OverrideSpecError::UnknownMuteGroup(group_id))?;
        group.member_ids.remove(&channel_id);
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.mute_groups.remove(&group_id);
        }
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::MuteGroupToggle)
    }

    pub fn assign_channel_to_dca_group(
        &mut self,
        channel_id: u32,
        dca_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(OverrideSpecError::UnknownChannel(channel_id));
        }
        let group = self
            .dca_groups
            .get_mut(&dca_id)
            .ok_or(OverrideSpecError::UnknownDcaGroup(dca_id))?;
        group.member_ids.insert(channel_id);
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.dca_groups.insert(dca_id);
        }
        if let Some(spill) = self.active_spill.as_mut()
            && spill.dca_id == dca_id
        {
            spill.active_members.insert(channel_id);
        }
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::DcaGroupToggle)
    }

    pub fn remove_channel_from_dca_group(
        &mut self,
        channel_id: u32,
        dca_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        if !self.channels.contains_key(&channel_id) {
            return Err(OverrideSpecError::UnknownChannel(channel_id));
        }
        let group = self
            .dca_groups
            .get_mut(&dca_id)
            .ok_or(OverrideSpecError::UnknownDcaGroup(dca_id))?;
        group.member_ids.remove(&channel_id);
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.dca_groups.remove(&dca_id);
        }
        if let Some(spill) = self.active_spill.as_mut()
            && spill.dca_id == dca_id
        {
            spill.active_members.remove(&channel_id);
        }
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::DcaGroupToggle)
    }

    pub fn set_channel_safe_policy(
        &mut self,
        channel_id: u32,
        safe_policy: ChannelMuteSafePolicy,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
        ch.safe_policy = safe_policy;
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::SafePolicyChanged)
    }

    pub fn set_manual_mute(
        &mut self,
        channel_id: u32,
        muted: bool,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
        ch.manual_muted = muted;
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::ManualToggle)
    }

    pub fn set_hard_mute(
        &mut self,
        channel_id: u32,
        muted: bool,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
        ch.hard_muted = muted;
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::EmergencyToggle)
    }

    pub fn set_mute_group_muted(
        &mut self,
        group_id: u32,
        muted: bool,
    ) -> Result<Vec<ResolutionDecision>, OverrideSpecError> {
        let member_ids = {
            let group = self
                .mute_groups
                .get_mut(&group_id)
                .ok_or(OverrideSpecError::UnknownMuteGroup(group_id))?;
            group.muted = muted;
            group.member_ids.clone()
        };
        self.advance_epoch();
        let mut decisions = Vec::with_capacity(member_ids.len());
        for channel_id in member_ids {
            decisions.push(
                self.apply_channel_resolution(channel_id, TransitionReason::MuteGroupToggle)?,
            );
        }
        Ok(decisions)
    }

    pub fn set_dca_group_muted(
        &mut self,
        dca_id: u32,
        muted: bool,
    ) -> Result<Vec<ResolutionDecision>, OverrideSpecError> {
        let member_ids = {
            let group = self
                .dca_groups
                .get_mut(&dca_id)
                .ok_or(OverrideSpecError::UnknownDcaGroup(dca_id))?;
            group.muted = muted;
            group.member_ids.clone()
        };
        self.advance_epoch();
        let mut decisions = Vec::with_capacity(member_ids.len());
        for channel_id in member_ids {
            decisions
                .push(self.apply_channel_resolution(channel_id, TransitionReason::DcaGroupToggle)?);
        }
        Ok(decisions)
    }

    pub fn engage_dca_spill(
        &mut self,
        dca_id: u32,
        mode: SpillMode,
    ) -> Result<Vec<ResolutionDecision>, OverrideSpecError> {
        if mode == SpillMode::Inactive {
            return Err(OverrideSpecError::InvalidSpillMode);
        }
        if let Some(current) = &self.active_spill {
            return Err(OverrideSpecError::SpillAlreadyActive(current.dca_id));
        }
        let members = self
            .dca_groups
            .get(&dca_id)
            .ok_or(OverrideSpecError::UnknownDcaGroup(dca_id))?
            .member_ids
            .clone();

        self.advance_epoch();
        let channel_ids: Vec<u32> = self.channels.keys().copied().collect();
        for channel_id in &channel_ids {
            if mode == SpillMode::ExclusiveSoloLike && !members.contains(channel_id) {
                self.capture_snapshot_internal(*channel_id, OverrideLayer::SpillOverride)?;
            }
        }

        self.active_spill = Some(SpillSession {
            dca_id,
            mode,
            active_members: members,
            started_epoch: self.epoch,
        });

        Ok(self.recompute_all_with_current_epoch(TransitionReason::SpillEngaged))
    }

    pub fn release_dca_spill(&mut self) -> Result<RestoreReport, OverrideSpecError> {
        let session = self
            .active_spill
            .take()
            .ok_or(OverrideSpecError::NoActiveSpill)?;

        self.advance_epoch();
        let mut restored_channels = BTreeSet::new();
        let mut skipped_safe_channels = BTreeSet::new();
        let mut skipped_emergency_channels = BTreeSet::new();

        let channel_ids: Vec<u32> = self.channels.keys().copied().collect();
        for channel_id in channel_ids {
            if session.mode == SpillMode::ExclusiveSoloLike
                && !session.active_members.contains(&channel_id)
            {
                let (hard_muted, safe_blocks_spill) = match self.channels.get(&channel_id) {
                    Some(ch) => (
                        ch.hard_muted,
                        ch.safe_policy.blocks_layer(OverrideLayer::SpillOverride),
                    ),
                    None => continue,
                };
                if hard_muted {
                    skipped_emergency_channels.insert(channel_id);
                    self.pop_spill_snapshot_if_present(channel_id);
                } else if safe_blocks_spill {
                    skipped_safe_channels.insert(channel_id);
                    self.pop_spill_snapshot_if_present(channel_id);
                } else if let Some(snapshot) = self.pop_spill_snapshot_if_present(channel_id) {
                    if let Some(ch) = self.channels.get_mut(&channel_id) {
                        ch.manual_muted = snapshot.previous_manual_muted;
                    }
                    restored_channels.insert(channel_id);
                }
            }
            let _ = self.apply_channel_resolution(channel_id, TransitionReason::SpillReleased);
        }

        Ok(RestoreReport {
            restored_channels,
            skipped_safe_channels,
            skipped_emergency_channels,
            epoch: self.epoch,
        })
    }

    pub fn snapshot_channel_state(
        &mut self,
        channel_id: u32,
        layer: OverrideLayer,
    ) -> Result<ChannelRestoreSnapshot, OverrideSpecError> {
        self.advance_epoch();
        self.capture_snapshot_internal(channel_id, layer)
    }

    pub fn restore_channel_last(
        &mut self,
        channel_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
        if ch.hard_muted {
            return Err(OverrideSpecError::EmergencyLockActive(channel_id));
        }
        let snapshot = ch
            .restore_stack
            .pop()
            .ok_or(OverrideSpecError::EmptyRestoreStack(channel_id))?;
        ch.manual_muted = snapshot.previous_manual_muted;
        self.advance_epoch();
        self.apply_channel_resolution(channel_id, TransitionReason::LinkedRestoreApplied)
    }

    pub fn evaluate_channel(
        &self,
        channel_id: u32,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;

        let mut active_sources = BTreeSet::new();
        if ch.manual_muted {
            active_sources.insert(OverrideLayer::ManualChannel);
        }
        if ch
            .mute_groups
            .iter()
            .any(|gid| self.mute_groups.get(gid).is_some_and(|g| g.muted))
        {
            active_sources.insert(OverrideLayer::MuteGroup);
        }
        if ch
            .dca_groups
            .iter()
            .any(|did| self.dca_groups.get(did).is_some_and(|g| g.muted))
        {
            active_sources.insert(OverrideLayer::DcaGroup);
        }
        if let Some(spill) = &self.active_spill
            && spill.mode == SpillMode::ExclusiveSoloLike
            && !spill.active_members.contains(&channel_id)
        {
            active_sources.insert(OverrideLayer::SpillOverride);
        }
        if ch.hard_muted {
            active_sources.insert(OverrideLayer::HardMuteEmergency);
        }

        let mut suppressed_by_safe = BTreeSet::new();
        let mut winning_layer: Option<OverrideLayer> = None;

        for layer in &active_sources {
            if ch.safe_policy.blocks_layer(*layer) {
                suppressed_by_safe.insert(*layer);
                continue;
            }
            match winning_layer {
                None => winning_layer = Some(*layer),
                Some(current) if layer.priority() >= current.priority() => {
                    winning_layer = Some(*layer);
                }
                Some(_) => {}
            }
        }

        Ok(ResolutionDecision {
            channel_id,
            effective_muted: winning_layer.is_some(),
            winning_layer,
            suppressed_by_safe,
            active_sources,
        })
    }

    pub fn recompute_all(&mut self, reason: TransitionReason) -> Vec<ResolutionDecision> {
        self.advance_epoch();
        self.recompute_all_with_current_epoch(reason)
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn channel(&self, id: u32) -> Option<&ChannelMuteNode> {
        self.channels.get(&id)
    }

    pub fn mute_group(&self, id: u32) -> Option<&GroupState> {
        self.mute_groups.get(&id)
    }

    pub fn dca_group(&self, id: u32) -> Option<&GroupState> {
        self.dca_groups.get(&id)
    }

    pub fn active_spill(&self) -> Option<&SpillSession> {
        self.active_spill.as_ref()
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn muted_channel_ids(&self) -> BTreeSet<u32> {
        self.channels
            .values()
            .filter(|ch| ch.effective_muted)
            .map(|ch| ch.id)
            .collect()
    }

    fn advance_epoch(&mut self) {
        self.epoch = self.epoch.saturating_add(1);
    }

    fn capture_snapshot_internal(
        &mut self,
        channel_id: u32,
        layer: OverrideLayer,
    ) -> Result<ChannelRestoreSnapshot, OverrideSpecError> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
        let snapshot = ChannelRestoreSnapshot {
            previous_manual_muted: ch.manual_muted,
            captured_effective_muted: ch.effective_muted,
            captured_epoch: self.epoch,
            captured_by_layer: layer,
        };
        if ch.restore_stack.len() >= self.max_restore_depth {
            ch.restore_stack.remove(0);
        }
        ch.restore_stack.push(snapshot.clone());
        Ok(snapshot)
    }

    fn pop_spill_snapshot_if_present(&mut self, channel_id: u32) -> Option<ChannelRestoreSnapshot> {
        let ch = self.channels.get_mut(&channel_id)?;
        if ch
            .restore_stack
            .last()
            .is_some_and(|s| s.captured_by_layer == OverrideLayer::SpillOverride)
        {
            ch.restore_stack.pop()
        } else {
            None
        }
    }

    fn recompute_all_with_current_epoch(
        &mut self,
        reason: TransitionReason,
    ) -> Vec<ResolutionDecision> {
        let ids: Vec<u32> = self.channels.keys().copied().collect();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(decision) = self.apply_channel_resolution(id, reason) {
                out.push(decision);
            }
        }
        out
    }

    fn apply_channel_resolution(
        &mut self,
        channel_id: u32,
        reason: TransitionReason,
    ) -> Result<ResolutionDecision, OverrideSpecError> {
        let decision = self.evaluate_channel(channel_id)?;
        let (previous_muted, changed) = {
            let ch = self
                .channels
                .get_mut(&channel_id)
                .ok_or(OverrideSpecError::UnknownChannel(channel_id))?;
            let prev = ch.effective_muted;
            ch.effective_muted = decision.effective_muted;
            ch.winning_layer = decision.winning_layer;
            ch.safe_suppressed_layers = decision.suppressed_by_safe.clone();
            (prev, prev != decision.effective_muted)
        };
        if changed && self.max_audit_entries > 0 {
            if self.audit_log.len() >= self.max_audit_entries {
                self.audit_log.remove(0);
            }
            self.audit_log.push(AuditEntry {
                epoch: self.epoch,
                channel_id,
                previous_muted,
                new_muted: decision.effective_muted,
                winning_layer: decision.winning_layer,
                reason,
            });
        }
        Ok(decision)
    }
}

#[cfg(test)]
mod tests;
