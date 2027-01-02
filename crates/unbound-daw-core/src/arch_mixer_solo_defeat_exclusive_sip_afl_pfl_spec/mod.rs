use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;

const MIN_FADER_DB_TENTHS: i32 = -1440;
const MAX_FADER_DB_TENTHS: i32 = 120;
const MIN_DIM_DB_TENTHS: i32 = -600;
const MAX_DIM_DB_TENTHS: i32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct StripId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct BusId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct SoloGroupId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Default)]
pub struct ArbitrationRevision(pub u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StripKind {
    AudioTrack,
    InstrumentTrack,
    AuxReturn,
    FxBus,
    VcaGroup,
    SubGroup,
    MasterBus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ListeningMode {
    Sip,
    Afl,
    Pfl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SoloLatchPolicy {
    Exclusive,
    Additive,
    MomentaryExclusive,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SoloDefeatSource {
    ManualUser,
    UpstreamAutoPropagated,
    DownstreamAutoPropagated,
    FxReturnAutoProtected,
    SystemProtected,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum EffectiveAudibleState {
    AudibleDirectSolo,
    AudibleByDefeat,
    AudibleByLink,
    MutedByUser,
    MutedBySolo,
    NormalAudible,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum TapPoint {
    None,
    MainBusInPlace,
    AfterFaderListen,
    PreFaderListen,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MonitorBusRoute {
    MainProgram,
    CueListenBus,
    DimmedMainPlusCue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArbitrationError {
    StripNotFound { strip_id: u32 },
    DuplicateStrip { strip_id: u32 },
    EmptyStripName { strip_id: u32 },
    InvalidBusLink { from_strip: u32, to_strip: u32 },
    MasterBusCannotSolo { strip_id: u32 },
    SoloLimitExceeded { limit: usize },
    RoutingCycleDetected { strip_id: u32 },
    ModeLockedBySystem { current_mode: ListeningMode },
    InvalidAttenuationDb { db_tenths: i32 },
    MomentaryNotActive,
    UnknownSnapshotId { snapshot_id: u32 },
    SelfRouteForbidden { strip_id: u32 },
    InvalidFaderLevel { db_tenths: i32 },
    InvalidSoloLimit,
    EmptyMixerTopology,
    InvariantViolation { detail: String },
}

impl fmt::Display for ArbitrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StripNotFound { strip_id } => {
                write!(f, "未找到编号为 {} 的混音通道", strip_id)
            }
            Self::DuplicateStrip { strip_id } => {
                write!(f, "混音通道编号 {} 已存在，禁止重复注册", strip_id)
            }
            Self::EmptyStripName { strip_id } => {
                write!(f, "混音通道 {} 的名称不能为空", strip_id)
            }
            Self::InvalidBusLink {
                from_strip,
                to_strip,
            } => {
                write!(
                    f,
                    "无效的母线路由连接：通道 {} 到通道 {}",
                    from_strip, to_strip
                )
            }
            Self::MasterBusCannotSolo { strip_id } => {
                write!(f, "主母线或系统保护通道 {} 禁止直接独奏", strip_id)
            }
            Self::SoloLimitExceeded { limit } => {
                write!(f, "同时独奏通道数量已达到上限 {}", limit)
            }
            Self::RoutingCycleDetected { strip_id } => {
                write!(f, "检测到路由反馈环路，涉及通道 {}", strip_id)
            }
            Self::ModeLockedBySystem { current_mode } => {
                let mode_name = match current_mode {
                    ListeningMode::Sip => "原位独奏",
                    ListeningMode::Afl => "推子后监听",
                    ListeningMode::Pfl => "推子前监听",
                };
                write!(f, "监听模式已被系统锁定，当前保持为{}", mode_name)
            }
            Self::InvalidAttenuationDb { db_tenths } => {
                write!(f, "无效的主监听衰减值 {}（允许范围 -600 至 0）", db_tenths)
            }
            Self::MomentaryNotActive => {
                write!(f, "当前没有正在进行的临时独占试听会话")
            }
            Self::UnknownSnapshotId { snapshot_id } => {
                write!(f, "未找到编号为 {} 的独奏监听快照", snapshot_id)
            }
            Self::SelfRouteForbidden { strip_id } => {
                write!(f, "禁止通道 {} 建立指向自身的路由连接", strip_id)
            }
            Self::InvalidFaderLevel { db_tenths } => {
                write!(f, "无效的推子增益值 {}（允许范围 -1440 至 120）", db_tenths)
            }
            Self::InvalidSoloLimit => {
                write!(f, "最大并发独奏上限必须大于 0")
            }
            Self::EmptyMixerTopology => {
                write!(f, "混音台通道拓扑为空，无法执行仲裁")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "仲裁不变量校验失败：{}", detail)
            }
        }
    }
}

impl Error for ArbitrationError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArbitrationPolicy {
    pub default_mode: ListeningMode,
    pub latch_policy: SoloLatchPolicy,
    pub max_concurrent_solos: usize,
    pub pfl_dim_main_db_tenths: i32,
    pub afl_dim_main_db_tenths: i32,
    pub auto_defeat_fx_returns: bool,
    pub auto_defeat_downstream_buses: bool,
    pub auto_defeat_upstream_sources: bool,
    pub sip_respects_user_mute_on_soloed: bool,
    pub preserve_defeat_on_clear_all_solo: bool,
    pub allow_exclusive_override_additive: bool,
    pub momentary_restores_previous_mode: bool,
}

impl Default for ArbitrationPolicy {
    fn default() -> Self {
        Self {
            default_mode: ListeningMode::Sip,
            latch_policy: SoloLatchPolicy::Additive,
            max_concurrent_solos: 64,
            pfl_dim_main_db_tenths: -180,
            afl_dim_main_db_tenths: -120,
            auto_defeat_fx_returns: true,
            auto_defeat_downstream_buses: true,
            auto_defeat_upstream_sources: true,
            sip_respects_user_mute_on_soloed: false,
            preserve_defeat_on_clear_all_solo: true,
            allow_exclusive_override_additive: true,
            momentary_restores_previous_mode: true,
        }
    }
}

impl ArbitrationPolicy {
    pub fn validate(&self) -> Result<(), ArbitrationError> {
        if self.max_concurrent_solos == 0 {
            return Err(ArbitrationError::InvalidSoloLimit);
        }
        if !(MIN_DIM_DB_TENTHS..=MAX_DIM_DB_TENTHS).contains(&self.pfl_dim_main_db_tenths) {
            return Err(ArbitrationError::InvalidAttenuationDb {
                db_tenths: self.pfl_dim_main_db_tenths,
            });
        }
        if !(MIN_DIM_DB_TENTHS..=MAX_DIM_DB_TENTHS).contains(&self.afl_dim_main_db_tenths) {
            return Err(ArbitrationError::InvalidAttenuationDb {
                db_tenths: self.afl_dim_main_db_tenths,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelStripSpec {
    pub id: StripId,
    pub name: String,
    pub kind: StripKind,
    pub bus_id: BusId,
    pub group_id: Option<SoloGroupId>,
    pub fader_db_tenths: i32,
    pub user_muted: bool,
    pub solo_requested: bool,
    pub solo_defeat_manual: bool,
    pub system_protected: bool,
    pub feeds_into: BTreeSet<StripId>,
    pub sidechain_to: BTreeSet<StripId>,
}

impl ChannelStripSpec {
    pub fn new(id: StripId, name: String, kind: StripKind, bus_id: BusId) -> Self {
        let protected = kind == StripKind::MasterBus;
        Self {
            id,
            name,
            kind,
            bus_id,
            group_id: None,
            fader_db_tenths: 0,
            user_muted: false,
            solo_requested: false,
            solo_defeat_manual: false,
            system_protected: protected,
            feeds_into: BTreeSet::new(),
            sidechain_to: BTreeSet::new(),
        }
    }

    pub fn is_protected(&self) -> bool {
        self.system_protected || self.kind == StripKind::MasterBus
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StripDecision {
    pub strip_id: StripId,
    pub audible_state: EffectiveAudibleState,
    pub main_bus_gain_active: bool,
    pub listen_bus_active: bool,
    pub tap_point: TapPoint,
    pub defeat_sources: BTreeSet<SoloDefeatSource>,
    pub effective_gain_db_tenths: i32,
    pub is_dimmed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorArbitrationSnapshot {
    pub revision: ArbitrationRevision,
    pub mode: ListeningMode,
    pub latch_policy: SoloLatchPolicy,
    pub monitor_route: MonitorBusRoute,
    pub main_dim_db_tenths: i32,
    pub active_solo_strips: BTreeSet<StripId>,
    pub defeated_strips: BTreeSet<StripId>,
    pub audible_count: usize,
    pub muted_by_solo_count: usize,
    pub strip_decisions: BTreeMap<StripId, StripDecision>,
    pub momentary_active: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SoloStateBookmark {
    pub id: u32,
    pub mode: ListeningMode,
    pub latch_policy: SoloLatchPolicy,
    pub soloed_strips: BTreeSet<StripId>,
    pub manual_defeats: BTreeSet<StripId>,
    pub user_mutes: BTreeSet<StripId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MixerSoloArbitrator {
    policy: ArbitrationPolicy,
    current_mode: ListeningMode,
    current_latch: SoloLatchPolicy,
    mode_locked: bool,
    revision: ArbitrationRevision,
    strips: BTreeMap<StripId, ChannelStripSpec>,
    groups: BTreeMap<SoloGroupId, BTreeSet<StripId>>,
    momentary_backup: Option<SoloStateBookmark>,
    snapshots: BTreeMap<u32, SoloStateBookmark>,
    next_snapshot_id: u32,
}

impl MixerSoloArbitrator {
    pub fn new(policy: ArbitrationPolicy) -> Result<Self, ArbitrationError> {
        policy.validate()?;
        let mode = policy.default_mode;
        let latch = policy.latch_policy;
        Ok(Self {
            policy,
            current_mode: mode,
            current_latch: latch,
            mode_locked: false,
            revision: ArbitrationRevision(0),
            strips: BTreeMap::new(),
            groups: BTreeMap::new(),
            momentary_backup: None,
            snapshots: BTreeMap::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn policy(&self) -> &ArbitrationPolicy {
        &self.policy
    }

    pub fn current_mode(&self) -> ListeningMode {
        self.current_mode
    }

    pub fn current_latch_policy(&self) -> SoloLatchPolicy {
        self.current_latch
    }

    pub fn revision(&self) -> ArbitrationRevision {
        self.revision
    }

    pub fn strip_count(&self) -> usize {
        self.strips.len()
    }

    pub fn strip(&self, strip_id: StripId) -> Option<&ChannelStripSpec> {
        self.strips.get(&strip_id)
    }

    pub fn set_mode_locked(&mut self, locked: bool) {
        self.mode_locked = locked;
    }

    pub fn set_latch_policy(&mut self, latch: SoloLatchPolicy) {
        self.current_latch = latch;
        self.bump_revision();
    }

    pub fn register_strip(&mut self, mut strip: ChannelStripSpec) -> Result<(), ArbitrationError> {
        if self.strips.contains_key(&strip.id) {
            return Err(ArbitrationError::DuplicateStrip {
                strip_id: strip.id.0,
            });
        }
        if strip.name.trim().is_empty() {
            return Err(ArbitrationError::EmptyStripName {
                strip_id: strip.id.0,
            });
        }
        if !(MIN_FADER_DB_TENTHS..=MAX_FADER_DB_TENTHS).contains(&strip.fader_db_tenths) {
            return Err(ArbitrationError::InvalidFaderLevel {
                db_tenths: strip.fader_db_tenths,
            });
        }
        if strip.feeds_into.contains(&strip.id) || strip.sidechain_to.contains(&strip.id) {
            return Err(ArbitrationError::SelfRouteForbidden {
                strip_id: strip.id.0,
            });
        }
        if strip.kind == StripKind::MasterBus {
            strip.system_protected = true;
            strip.solo_requested = false;
        }
        let strip_id = strip.id;
        let maybe_group = strip.group_id;
        let initial_feeds = strip.feeds_into.clone();
        self.strips.insert(strip_id, strip);
        if let Some(cycle_id) = self.find_cycle_node() {
            self.strips.remove(&strip_id);
            return Err(ArbitrationError::RoutingCycleDetected {
                strip_id: cycle_id.0,
            });
        }
        if !initial_feeds.is_empty() {
            for target in initial_feeds {
                if !self.strips.contains_key(&target) {
                    self.strips.remove(&strip_id);
                    return Err(ArbitrationError::InvalidBusLink {
                        from_strip: strip_id.0,
                        to_strip: target.0,
                    });
                }
            }
        }
        if let Some(group_id) = maybe_group {
            self.groups.entry(group_id).or_default().insert(strip_id);
        }
        self.bump_revision();
        Ok(())
    }

    pub fn connect_route(&mut self, from: StripId, to: StripId) -> Result<(), ArbitrationError> {
        if from == to {
            return Err(ArbitrationError::SelfRouteForbidden { strip_id: from.0 });
        }
        if !self.strips.contains_key(&from) || !self.strips.contains_key(&to) {
            return Err(ArbitrationError::InvalidBusLink {
                from_strip: from.0,
                to_strip: to.0,
            });
        }
        if let Some(spec) = self.strips.get_mut(&from) {
            spec.feeds_into.insert(to);
        }
        if let Some(cycle_id) = self.find_cycle_node() {
            if let Some(spec) = self.strips.get_mut(&from) {
                spec.feeds_into.remove(&to);
            }
            return Err(ArbitrationError::RoutingCycleDetected {
                strip_id: cycle_id.0,
            });
        }
        self.bump_revision();
        Ok(())
    }

    pub fn disconnect_route(&mut self, from: StripId, to: StripId) -> Result<(), ArbitrationError> {
        let spec = self
            .strips
            .get_mut(&from)
            .ok_or(ArbitrationError::StripNotFound { strip_id: from.0 })?;
        spec.feeds_into.remove(&to);
        self.bump_revision();
        Ok(())
    }

    pub fn connect_sidechain(
        &mut self,
        source: StripId,
        target: StripId,
    ) -> Result<(), ArbitrationError> {
        if source == target {
            return Err(ArbitrationError::SelfRouteForbidden { strip_id: source.0 });
        }
        if !self.strips.contains_key(&source) || !self.strips.contains_key(&target) {
            return Err(ArbitrationError::InvalidBusLink {
                from_strip: source.0,
                to_strip: target.0,
            });
        }
        if let Some(spec) = self.strips.get_mut(&source) {
            spec.sidechain_to.insert(target);
        }
        self.bump_revision();
        Ok(())
    }

    pub fn bind_solo_group(
        &mut self,
        group_id: SoloGroupId,
        strip_id: StripId,
    ) -> Result<(), ArbitrationError> {
        let spec = self
            .strips
            .get_mut(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?;
        if let Some(old_group) = spec.group_id
            && old_group != group_id
            && let Some(members) = self.groups.get_mut(&old_group)
        {
            members.remove(&strip_id);
        }
        spec.group_id = Some(group_id);
        self.groups.entry(group_id).or_default().insert(strip_id);
        self.bump_revision();
        Ok(())
    }

    pub fn set_listening_mode(&mut self, mode: ListeningMode) -> Result<(), ArbitrationError> {
        if self.mode_locked && mode != self.current_mode {
            return Err(ArbitrationError::ModeLockedBySystem {
                current_mode: self.current_mode,
            });
        }
        self.current_mode = mode;
        self.bump_revision();
        Ok(())
    }

    pub fn toggle_solo(
        &mut self,
        strip_id: StripId,
        exclusive_override: bool,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let current = self
            .strips
            .get(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?
            .solo_requested;
        self.set_solo(strip_id, !current, exclusive_override)
    }

    pub fn set_solo(
        &mut self,
        strip_id: StripId,
        enabled: bool,
        exclusive_override: bool,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let (is_protected, group_id) = match self.strips.get(&strip_id) {
            Some(spec) => (spec.is_protected(), spec.group_id),
            None => {
                return Err(ArbitrationError::StripNotFound {
                    strip_id: strip_id.0,
                });
            }
        };
        if enabled && is_protected {
            return Err(ArbitrationError::MasterBusCannotSolo {
                strip_id: strip_id.0,
            });
        }
        let target_members = self.expand_group_members(strip_id, group_id);
        let exclusive = match self.current_latch {
            SoloLatchPolicy::Exclusive | SoloLatchPolicy::MomentaryExclusive => true,
            SoloLatchPolicy::Additive => {
                exclusive_override && self.policy.allow_exclusive_override_additive
            }
        };
        if enabled {
            if exclusive {
                for spec in self.strips.values_mut() {
                    if !target_members.contains(&spec.id) {
                        spec.solo_requested = false;
                    }
                }
            }
            let current_active = self.strips.values().filter(|s| s.solo_requested).count();
            let newly_added = target_members
                .iter()
                .filter(|id| {
                    matches!(
                        self.strips.get(id),
                        Some(s) if !s.solo_requested && !s.is_protected()
                    )
                })
                .count();
            if current_active + newly_added > self.policy.max_concurrent_solos {
                return Err(ArbitrationError::SoloLimitExceeded {
                    limit: self.policy.max_concurrent_solos,
                });
            }
        }
        for member_id in target_members {
            if let Some(spec) = self.strips.get_mut(&member_id)
                && !spec.is_protected()
            {
                spec.solo_requested = enabled;
            }
        }
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn clear_all_solos(&mut self) -> MonitorArbitrationSnapshot {
        for spec in self.strips.values_mut() {
            spec.solo_requested = false;
            if !self.policy.preserve_defeat_on_clear_all_solo {
                spec.solo_defeat_manual = false;
            }
        }
        self.momentary_backup = None;
        self.bump_revision();
        self.evaluate()
    }

    pub fn set_manual_defeat(
        &mut self,
        strip_id: StripId,
        enabled: bool,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let spec = self
            .strips
            .get_mut(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?;
        spec.solo_defeat_manual = enabled;
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn set_user_mute(
        &mut self,
        strip_id: StripId,
        muted: bool,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let spec = self
            .strips
            .get_mut(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?;
        spec.user_muted = muted;
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn set_fader_db_tenths(
        &mut self,
        strip_id: StripId,
        db_tenths: i32,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        if !(MIN_FADER_DB_TENTHS..=MAX_FADER_DB_TENTHS).contains(&db_tenths) {
            return Err(ArbitrationError::InvalidFaderLevel { db_tenths });
        }
        let spec = self
            .strips
            .get_mut(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?;
        spec.fader_db_tenths = db_tenths;
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn begin_momentary_exclusive(
        &mut self,
        strip_id: StripId,
        mode: ListeningMode,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let spec = self
            .strips
            .get(&strip_id)
            .ok_or(ArbitrationError::StripNotFound {
                strip_id: strip_id.0,
            })?;
        if spec.is_protected() {
            return Err(ArbitrationError::MasterBusCannotSolo {
                strip_id: strip_id.0,
            });
        }
        if self.mode_locked && mode != self.current_mode {
            return Err(ArbitrationError::ModeLockedBySystem {
                current_mode: self.current_mode,
            });
        }
        if self.momentary_backup.is_none() {
            self.momentary_backup = Some(self.capture_bookmark(0));
        }
        self.current_mode = mode;
        for item in self.strips.values_mut() {
            item.solo_requested = item.id == strip_id;
        }
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn end_momentary_exclusive(
        &mut self,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let backup = match self.momentary_backup.take() {
            Some(item) => item,
            None => return Err(ArbitrationError::MomentaryNotActive),
        };
        if self.policy.momentary_restores_previous_mode {
            self.current_mode = backup.mode;
        }
        self.current_latch = backup.latch_policy;
        for spec in self.strips.values_mut() {
            spec.solo_requested = backup.soloed_strips.contains(&spec.id);
        }
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn save_snapshot(&mut self) -> u32 {
        let id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let bookmark = self.capture_bookmark(id);
        self.snapshots.insert(id, bookmark);
        id
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot_id: u32,
    ) -> Result<MonitorArbitrationSnapshot, ArbitrationError> {
        let bookmark = self
            .snapshots
            .get(&snapshot_id)
            .cloned()
            .ok_or(ArbitrationError::UnknownSnapshotId { snapshot_id })?;
        if self.mode_locked && bookmark.mode != self.current_mode {
            return Err(ArbitrationError::ModeLockedBySystem {
                current_mode: self.current_mode,
            });
        }
        self.current_mode = bookmark.mode;
        self.current_latch = bookmark.latch_policy;
        for spec in self.strips.values_mut() {
            spec.solo_requested = bookmark.soloed_strips.contains(&spec.id) && !spec.is_protected();
            spec.solo_defeat_manual = bookmark.manual_defeats.contains(&spec.id);
            spec.user_muted = bookmark.user_mutes.contains(&spec.id);
        }
        self.momentary_backup = None;
        self.bump_revision();
        Ok(self.evaluate())
    }

    pub fn evaluate(&self) -> MonitorArbitrationSnapshot {
        let active_solo_strips: BTreeSet<StripId> = self
            .strips
            .values()
            .filter(|s| s.solo_requested && !s.is_protected())
            .map(|s| s.id)
            .collect();
        let has_solo = !active_solo_strips.is_empty();
        let defeat_map = self.compute_defeat_sources(&active_solo_strips);
        let defeated_strips: BTreeSet<StripId> = defeat_map
            .iter()
            .filter(|(_, sources)| !sources.is_empty())
            .map(|(id, _)| *id)
            .collect();
        let (monitor_route, main_dim_db_tenths) = if !has_solo {
            (MonitorBusRoute::MainProgram, 0)
        } else {
            match self.current_mode {
                ListeningMode::Sip => (MonitorBusRoute::MainProgram, 0),
                ListeningMode::Afl => {
                    let dim = self.policy.afl_dim_main_db_tenths;
                    let route = if dim <= MIN_DIM_DB_TENTHS {
                        MonitorBusRoute::CueListenBus
                    } else {
                        MonitorBusRoute::DimmedMainPlusCue
                    };
                    (route, dim)
                }
                ListeningMode::Pfl => {
                    let dim = self.policy.pfl_dim_main_db_tenths;
                    let route = if dim <= MIN_DIM_DB_TENTHS {
                        MonitorBusRoute::CueListenBus
                    } else {
                        MonitorBusRoute::DimmedMainPlusCue
                    };
                    (route, dim)
                }
            }
        };

        let mut strip_decisions = BTreeMap::new();
        let mut audible_count = 0usize;
        let mut muted_by_solo_count = 0usize;

        for spec in self.strips.values() {
            let sources = match defeat_map.get(&spec.id) {
                Some(set) => set.clone(),
                None => BTreeSet::new(),
            };
            let is_solo = active_solo_strips.contains(&spec.id);
            let is_defeated = !sources.is_empty();
            let decision = self.evaluate_single_strip(
                spec,
                has_solo,
                is_solo,
                is_defeated,
                sources,
                main_dim_db_tenths,
            );
            match decision.audible_state {
                EffectiveAudibleState::MutedBySolo => {
                    muted_by_solo_count += 1;
                }
                EffectiveAudibleState::MutedByUser => {}
                _ => {
                    audible_count += 1;
                }
            }
            strip_decisions.insert(spec.id, decision);
        }

        MonitorArbitrationSnapshot {
            revision: self.revision,
            mode: self.current_mode,
            latch_policy: self.current_latch,
            monitor_route,
            main_dim_db_tenths,
            active_solo_strips,
            defeated_strips,
            audible_count,
            muted_by_solo_count,
            strip_decisions,
            momentary_active: self.momentary_backup.is_some(),
        }
    }

    pub fn validate_invariants(&self) -> Result<(), ArbitrationError> {
        if self.strips.is_empty() {
            return Err(ArbitrationError::EmptyMixerTopology);
        }
        if let Some(cycle_id) = self.find_cycle_node() {
            return Err(ArbitrationError::RoutingCycleDetected {
                strip_id: cycle_id.0,
            });
        }
        let active_solos = self.strips.values().filter(|s| s.solo_requested).count();
        if active_solos > self.policy.max_concurrent_solos {
            return Err(ArbitrationError::SoloLimitExceeded {
                limit: self.policy.max_concurrent_solos,
            });
        }
        for spec in self.strips.values() {
            if spec.is_protected() && spec.solo_requested {
                return Err(ArbitrationError::InvariantViolation {
                    detail: format!("受保护通道 {} 不得处于独奏状态", spec.id.0),
                });
            }
        }
        Ok(())
    }

    fn evaluate_single_strip(
        &self,
        spec: &ChannelStripSpec,
        has_solo: bool,
        is_solo: bool,
        is_defeated: bool,
        defeat_sources: BTreeSet<SoloDefeatSource>,
        main_dim_db_tenths: i32,
    ) -> StripDecision {
        if !has_solo {
            let (audible_state, main_active, tap_point) = if spec.user_muted {
                (EffectiveAudibleState::MutedByUser, false, TapPoint::None)
            } else {
                (
                    EffectiveAudibleState::NormalAudible,
                    true,
                    TapPoint::MainBusInPlace,
                )
            };
            return StripDecision {
                strip_id: spec.id,
                audible_state,
                main_bus_gain_active: main_active,
                listen_bus_active: false,
                tap_point,
                defeat_sources,
                effective_gain_db_tenths: spec.fader_db_tenths,
                is_dimmed: false,
            };
        }

        match self.current_mode {
            ListeningMode::Sip => {
                if is_solo {
                    if self.policy.sip_respects_user_mute_on_soloed && spec.user_muted {
                        StripDecision {
                            strip_id: spec.id,
                            audible_state: EffectiveAudibleState::MutedByUser,
                            main_bus_gain_active: false,
                            listen_bus_active: false,
                            tap_point: TapPoint::None,
                            defeat_sources,
                            effective_gain_db_tenths: spec.fader_db_tenths,
                            is_dimmed: false,
                        }
                    } else {
                        StripDecision {
                            strip_id: spec.id,
                            audible_state: EffectiveAudibleState::AudibleDirectSolo,
                            main_bus_gain_active: true,
                            listen_bus_active: false,
                            tap_point: TapPoint::MainBusInPlace,
                            defeat_sources,
                            effective_gain_db_tenths: spec.fader_db_tenths,
                            is_dimmed: false,
                        }
                    }
                } else if is_defeated {
                    let is_defeat_priority = defeat_sources
                        .contains(&SoloDefeatSource::SystemProtected)
                        || defeat_sources.contains(&SoloDefeatSource::ManualUser)
                        || defeat_sources.contains(&SoloDefeatSource::FxReturnAutoProtected);
                    let is_link_only = !is_defeat_priority
                        && (defeat_sources.contains(&SoloDefeatSource::UpstreamAutoPropagated)
                            || defeat_sources
                                .contains(&SoloDefeatSource::DownstreamAutoPropagated));
                    if spec.user_muted {
                        StripDecision {
                            strip_id: spec.id,
                            audible_state: EffectiveAudibleState::MutedByUser,
                            main_bus_gain_active: false,
                            listen_bus_active: false,
                            tap_point: TapPoint::None,
                            defeat_sources,
                            effective_gain_db_tenths: spec.fader_db_tenths,
                            is_dimmed: false,
                        }
                    } else {
                        let state = if is_link_only {
                            EffectiveAudibleState::AudibleByLink
                        } else {
                            EffectiveAudibleState::AudibleByDefeat
                        };
                        StripDecision {
                            strip_id: spec.id,
                            audible_state: state,
                            main_bus_gain_active: true,
                            listen_bus_active: false,
                            tap_point: TapPoint::MainBusInPlace,
                            defeat_sources,
                            effective_gain_db_tenths: spec.fader_db_tenths,
                            is_dimmed: false,
                        }
                    }
                } else if spec.user_muted {
                    StripDecision {
                        strip_id: spec.id,
                        audible_state: EffectiveAudibleState::MutedByUser,
                        main_bus_gain_active: false,
                        listen_bus_active: false,
                        tap_point: TapPoint::None,
                        defeat_sources,
                        effective_gain_db_tenths: spec.fader_db_tenths,
                        is_dimmed: false,
                    }
                } else {
                    StripDecision {
                        strip_id: spec.id,
                        audible_state: EffectiveAudibleState::MutedBySolo,
                        main_bus_gain_active: false,
                        listen_bus_active: false,
                        tap_point: TapPoint::None,
                        defeat_sources,
                        effective_gain_db_tenths: spec.fader_db_tenths,
                        is_dimmed: false,
                    }
                }
            }
            ListeningMode::Afl => {
                if is_solo {
                    let audible_state = if spec.user_muted {
                        EffectiveAudibleState::MutedByUser
                    } else {
                        EffectiveAudibleState::AudibleDirectSolo
                    };
                    let listen_active = !spec.user_muted;
                    StripDecision {
                        strip_id: spec.id,
                        audible_state,
                        main_bus_gain_active: !spec.user_muted,
                        listen_bus_active: listen_active,
                        tap_point: if listen_active {
                            TapPoint::AfterFaderListen
                        } else {
                            TapPoint::None
                        },
                        defeat_sources,
                        effective_gain_db_tenths: spec.fader_db_tenths,
                        is_dimmed: false,
                    }
                } else {
                    let (audible_state, main_active) = if spec.user_muted {
                        (EffectiveAudibleState::MutedByUser, false)
                    } else if is_defeated {
                        (EffectiveAudibleState::AudibleByDefeat, true)
                    } else {
                        (EffectiveAudibleState::NormalAudible, true)
                    };
                    StripDecision {
                        strip_id: spec.id,
                        audible_state,
                        main_bus_gain_active: main_active,
                        listen_bus_active: false,
                        tap_point: if main_active {
                            TapPoint::MainBusInPlace
                        } else {
                            TapPoint::None
                        },
                        defeat_sources,
                        effective_gain_db_tenths: spec
                            .fader_db_tenths
                            .saturating_add(main_dim_db_tenths),
                        is_dimmed: main_active && main_dim_db_tenths < 0,
                    }
                }
            }
            ListeningMode::Pfl => {
                if is_solo {
                    StripDecision {
                        strip_id: spec.id,
                        audible_state: EffectiveAudibleState::AudibleDirectSolo,
                        main_bus_gain_active: !spec.user_muted,
                        listen_bus_active: true,
                        tap_point: TapPoint::PreFaderListen,
                        defeat_sources,
                        effective_gain_db_tenths: 0,
                        is_dimmed: false,
                    }
                } else {
                    let (audible_state, main_active) = if spec.user_muted {
                        (EffectiveAudibleState::MutedByUser, false)
                    } else if is_defeated {
                        (EffectiveAudibleState::AudibleByDefeat, true)
                    } else {
                        (EffectiveAudibleState::NormalAudible, true)
                    };
                    StripDecision {
                        strip_id: spec.id,
                        audible_state,
                        main_bus_gain_active: main_active,
                        listen_bus_active: false,
                        tap_point: if main_active {
                            TapPoint::MainBusInPlace
                        } else {
                            TapPoint::None
                        },
                        defeat_sources,
                        effective_gain_db_tenths: spec
                            .fader_db_tenths
                            .saturating_add(main_dim_db_tenths),
                        is_dimmed: main_active && main_dim_db_tenths < 0,
                    }
                }
            }
        }
    }

    fn compute_defeat_sources(
        &self,
        active_solos: &BTreeSet<StripId>,
    ) -> BTreeMap<StripId, BTreeSet<SoloDefeatSource>> {
        let mut map: BTreeMap<StripId, BTreeSet<SoloDefeatSource>> = BTreeMap::new();
        for spec in self.strips.values() {
            let entry = map.entry(spec.id).or_default();
            if spec.solo_defeat_manual {
                entry.insert(SoloDefeatSource::ManualUser);
            }
            if spec.is_protected() {
                entry.insert(SoloDefeatSource::SystemProtected);
            }
            if !active_solos.is_empty()
                && self.policy.auto_defeat_fx_returns
                && (spec.kind == StripKind::FxBus || spec.kind == StripKind::AuxReturn)
            {
                entry.insert(SoloDefeatSource::FxReturnAutoProtected);
            }
        }

        if active_solos.is_empty() {
            return map;
        }

        if self.policy.auto_defeat_downstream_buses {
            let mut queue: VecDeque<StripId> = active_solos.iter().copied().collect();
            let mut visited: BTreeSet<StripId> = active_solos.clone();
            while let Some(node) = queue.pop_front() {
                if let Some(spec) = self.strips.get(&node) {
                    for next in &spec.feeds_into {
                        if !active_solos.contains(next) {
                            map.entry(*next)
                                .or_default()
                                .insert(SoloDefeatSource::DownstreamAutoPropagated);
                        }
                        if visited.insert(*next) {
                            queue.push_back(*next);
                        }
                    }
                }
            }
        }

        if self.policy.auto_defeat_upstream_sources {
            let mut reverse: BTreeMap<StripId, BTreeSet<StripId>> = BTreeMap::new();
            for spec in self.strips.values() {
                for target in &spec.feeds_into {
                    reverse.entry(*target).or_default().insert(spec.id);
                }
                for target in &spec.sidechain_to {
                    reverse.entry(*target).or_default().insert(spec.id);
                }
            }
            let mut queue: VecDeque<StripId> = active_solos.iter().copied().collect();
            let mut visited: BTreeSet<StripId> = active_solos.clone();
            while let Some(node) = queue.pop_front() {
                if let Some(sources) = reverse.get(&node) {
                    for src in sources {
                        if !active_solos.contains(src) {
                            map.entry(*src)
                                .or_default()
                                .insert(SoloDefeatSource::UpstreamAutoPropagated);
                        }
                        if visited.insert(*src) {
                            queue.push_back(*src);
                        }
                    }
                }
            }
        }

        map
    }

    fn expand_group_members(
        &self,
        strip_id: StripId,
        group_id: Option<SoloGroupId>,
    ) -> BTreeSet<StripId> {
        let mut members = BTreeSet::new();
        members.insert(strip_id);
        if let Some(gid) = group_id
            && let Some(group_set) = self.groups.get(&gid)
        {
            for id in group_set {
                members.insert(*id);
            }
        }
        members
    }

    fn capture_bookmark(&self, id: u32) -> SoloStateBookmark {
        let soloed_strips = self
            .strips
            .values()
            .filter(|s| s.solo_requested)
            .map(|s| s.id)
            .collect();
        let manual_defeats = self
            .strips
            .values()
            .filter(|s| s.solo_defeat_manual)
            .map(|s| s.id)
            .collect();
        let user_mutes = self
            .strips
            .values()
            .filter(|s| s.user_muted)
            .map(|s| s.id)
            .collect();
        SoloStateBookmark {
            id,
            mode: self.current_mode,
            latch_policy: self.current_latch,
            soloed_strips,
            manual_defeats,
            user_mutes,
        }
    }

    fn find_cycle_node(&self) -> Option<StripId> {
        let mut color: BTreeMap<StripId, u8> = BTreeMap::new();
        for start in self.strips.keys() {
            if color.get(start).copied() == Some(2) {
                continue;
            }
            let mut stack: Vec<(StripId, usize)> = vec![(*start, 0)];
            color.insert(*start, 1);
            while let Some((node, idx)) = stack.last_mut() {
                let neighbors: Vec<StripId> = match self.strips.get(node) {
                    Some(spec) => spec.feeds_into.iter().copied().collect(),
                    None => Vec::new(),
                };
                if *idx < neighbors.len() {
                    let next = neighbors[*idx];
                    *idx += 1;
                    match color.get(&next).copied() {
                        Some(1) => return Some(next),
                        Some(2) => {}
                        _ => {
                            color.insert(next, 1);
                            stack.push((next, 0));
                        }
                    }
                } else {
                    let finished = *node;
                    color.insert(finished, 2);
                    stack.pop();
                }
            }
        }
        None
    }

    fn bump_revision(&mut self) {
        self.revision = ArbitrationRevision(self.revision.0.saturating_add(1));
    }
}

#[cfg(test)]
mod tests;
