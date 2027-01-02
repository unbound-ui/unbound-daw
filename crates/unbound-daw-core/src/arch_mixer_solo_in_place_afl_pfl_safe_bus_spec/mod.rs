use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ChannelId(String);

impl ChannelId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SoloBusError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SoloBusError::EmptyChannelId);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SoloBusError {
    EmptyChannelId,
    ChannelAlreadyExists { id: String },
    ChannelNotFound { id: String },
    InvalidBusKind { id: String },
    InvalidParentBus { channel_id: String, bus_id: String },
    SelfRoutingNotAllowed { id: String },
    RoutingCycleDetected { from: String, to: String },
    TargetNotFxReturn { from: String, to: String },
    InvalidSendLevel { from: String, to: String },
    InvalidFaderDb { id: String },
    MasterCannotBeSoloed { id: String },
    MasterCannotBeRouted { id: String },
    NoSnapshotAvailable,
}

impl fmt::Display for SoloBusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChannelId => write!(f, "通道标识不能为空"),
            Self::ChannelAlreadyExists { id } => write!(f, "通道已存在：{id}"),
            Self::ChannelNotFound { id } => write!(f, "未找到通道：{id}"),
            Self::InvalidBusKind { id } => write!(f, "目标通道不是可用的编组或主母线：{id}"),
            Self::InvalidParentBus { channel_id, bus_id } => {
                write!(f, "通道 {channel_id} 无法路由至母线 {bus_id}")
            }
            Self::SelfRoutingNotAllowed { id } => write!(f, "通道不能路由至自身：{id}"),
            Self::RoutingCycleDetected { from, to } => {
                write!(f, "检测到路由环路：{from} -> {to}")
            }
            Self::TargetNotFxReturn { from, to } => {
                write!(f, "通道 {from} 的效果发送目标不是 FX 返回通道：{to}")
            }
            Self::InvalidSendLevel { from, to } => {
                write!(f, "通道 {from} 到 {to} 的发送电平超出有效范围")
            }
            Self::InvalidFaderDb { id } => write!(f, "通道 {id} 的推子增益值无效"),
            Self::MasterCannotBeSoloed { id } => write!(f, "主母线不允许执行独奏：{id}"),
            Self::MasterCannotBeRouted { id } => write!(f, "主母线不允许再向上级母线路由：{id}"),
            Self::NoSnapshotAvailable => write!(f, "当前没有可恢复的独奏快照"),
        }
    }
}

impl Error for SoloBusError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelKind {
    Audio,
    Instrument,
    GroupBus,
    FxReturn,
    Metronome,
    Master,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoloMode {
    Sip,
    Afl,
    Pfl,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoloSelectionMode {
    Xor,
    Latch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ListenTapPoint {
    None,
    AfterFader,
    PreFader,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoloSafePolicy {
    Disabled,
    Enabled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonitorBusRoute {
    MainMix,
    ListenBus,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClearSoloOutcome {
    Cleared {
        restored_count: usize,
        prior_solo_ids: Vec<String>,
    },
    AlreadyClear,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixerChannelConfig {
    pub id: ChannelId,
    pub name: String,
    pub kind: ChannelKind,
    pub output_bus: Option<ChannelId>,
    pub fx_sends: BTreeMap<ChannelId, f64>,
    pub fader_db: f64,
    pub user_muted: bool,
    pub solo_safe: SoloSafePolicy,
}

impl MixerChannelConfig {
    pub fn new(id: ChannelId, name: impl Into<String>, kind: ChannelKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            output_bus: None,
            fx_sends: BTreeMap::new(),
            fader_db: 0.0,
            user_muted: false,
            solo_safe: SoloSafePolicy::Disabled,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelEvaluation {
    pub id: ChannelId,
    pub kind: ChannelKind,
    pub explicit_solo: bool,
    pub solo_safe: bool,
    pub user_muted: bool,
    pub implicit_sip_muted: bool,
    pub effective_muted: bool,
    pub bus_path_protected: bool,
    pub group_member_protected: bool,
    pub fx_return_protected: bool,
    pub listen_tap: ListenTapPoint,
    pub monitor_route: MonitorBusRoute,
    pub main_mix_audible: bool,
    pub listen_bus_audible: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListenBusState {
    pub active: bool,
    pub mode: SoloMode,
    pub tap_point: ListenTapPoint,
    pub active_channels: BTreeSet<ChannelId>,
    pub dim_main_mix_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixerEvaluation {
    pub solo_mode: SoloMode,
    pub selection_mode: SoloSelectionMode,
    pub any_solo_active: bool,
    pub sip_muting_active: bool,
    pub listen_bus: ListenBusState,
    pub channels: BTreeMap<ChannelId, ChannelEvaluation>,
    pub main_mix_audible_ids: BTreeSet<ChannelId>,
    pub listen_bus_audible_ids: BTreeSet<ChannelId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoloSnapshot {
    pub captured_solo_ids: BTreeSet<ChannelId>,
    pub captured_user_mutes: BTreeMap<ChannelId, bool>,
    pub solo_mode: SoloMode,
    pub selection_mode: SoloSelectionMode,
    pub sequence: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SoloBusEvent {
    SoloToggled {
        id: ChannelId,
        active: bool,
        selection_mode: SoloSelectionMode,
    },
    SoloModeChanged {
        previous: SoloMode,
        current: SoloMode,
    },
    SelectionModeChanged {
        previous: SoloSelectionMode,
        current: SoloSelectionMode,
    },
    SoloSafeChanged {
        id: ChannelId,
        policy: SoloSafePolicy,
    },
    UserMuteChanged {
        id: ChannelId,
        muted: bool,
    },
    ClearAllSolo {
        restored_count: usize,
        prior_solo_ids: Vec<String>,
    },
    SnapshotRestored {
        sequence: u64,
    },
}

#[derive(Clone, Debug)]
pub struct MixerSoloBusEngine {
    channels: BTreeMap<ChannelId, MixerChannelConfig>,
    soloed: BTreeSet<ChannelId>,
    solo_mode: SoloMode,
    selection_mode: SoloSelectionMode,
    last_snapshot: Option<SoloSnapshot>,
    events: Vec<SoloBusEvent>,
    sequence: u64,
}

impl MixerSoloBusEngine {
    pub fn new(solo_mode: SoloMode, selection_mode: SoloSelectionMode) -> Self {
        Self {
            channels: BTreeMap::new(),
            soloed: BTreeSet::new(),
            solo_mode,
            selection_mode,
            last_snapshot: None,
            events: Vec::new(),
            sequence: 0,
        }
    }

    pub fn solo_mode(&self) -> SoloMode {
        self.solo_mode
    }

    pub fn selection_mode(&self) -> SoloSelectionMode {
        self.selection_mode
    }

    pub fn soloed_ids(&self) -> &BTreeSet<ChannelId> {
        &self.soloed
    }

    pub fn events(&self) -> &[SoloBusEvent] {
        &self.events
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
    }

    pub fn last_snapshot(&self) -> Option<&SoloSnapshot> {
        self.last_snapshot.as_ref()
    }

    pub fn register_channel(&mut self, config: MixerChannelConfig) -> Result<(), SoloBusError> {
        if self.channels.contains_key(&config.id) {
            return Err(SoloBusError::ChannelAlreadyExists {
                id: config.id.to_string(),
            });
        }
        Self::validate_fader_db(&config.id, config.fader_db)?;
        if config.kind == ChannelKind::Master && config.output_bus.is_some() {
            return Err(SoloBusError::MasterCannotBeRouted {
                id: config.id.to_string(),
            });
        }
        if let Some(target) = &config.output_bus {
            if target == &config.id {
                return Err(SoloBusError::SelfRoutingNotAllowed {
                    id: config.id.to_string(),
                });
            }
            let target_channel =
                self.channels
                    .get(target)
                    .ok_or_else(|| SoloBusError::ChannelNotFound {
                        id: target.to_string(),
                    })?;
            if !matches!(
                target_channel.kind,
                ChannelKind::GroupBus | ChannelKind::Master
            ) {
                return Err(SoloBusError::InvalidParentBus {
                    channel_id: config.id.to_string(),
                    bus_id: target.to_string(),
                });
            }
        }
        for (fx_id, level) in &config.fx_sends {
            if fx_id == &config.id {
                return Err(SoloBusError::SelfRoutingNotAllowed {
                    id: config.id.to_string(),
                });
            }
            Self::validate_send_level(&config.id, fx_id, *level)?;
            let fx_channel =
                self.channels
                    .get(fx_id)
                    .ok_or_else(|| SoloBusError::ChannelNotFound {
                        id: fx_id.to_string(),
                    })?;
            if fx_channel.kind != ChannelKind::FxReturn {
                return Err(SoloBusError::TargetNotFxReturn {
                    from: config.id.to_string(),
                    to: fx_id.to_string(),
                });
            }
        }
        self.channels.insert(config.id.clone(), config);
        Ok(())
    }

    pub fn connect_output(
        &mut self,
        channel_id: &ChannelId,
        bus_id: Option<ChannelId>,
    ) -> Result<(), SoloBusError> {
        let source_kind = self
            .channels
            .get(channel_id)
            .ok_or_else(|| SoloBusError::ChannelNotFound {
                id: channel_id.to_string(),
            })?
            .kind;
        if source_kind == ChannelKind::Master && bus_id.is_some() {
            return Err(SoloBusError::MasterCannotBeRouted {
                id: channel_id.to_string(),
            });
        }
        if let Some(target) = &bus_id {
            if target == channel_id {
                return Err(SoloBusError::SelfRoutingNotAllowed {
                    id: channel_id.to_string(),
                });
            }
            let target_kind = self
                .channels
                .get(target)
                .ok_or_else(|| SoloBusError::ChannelNotFound {
                    id: target.to_string(),
                })?
                .kind;
            if !matches!(target_kind, ChannelKind::GroupBus | ChannelKind::Master) {
                return Err(SoloBusError::InvalidBusKind {
                    id: target.to_string(),
                });
            }
            if self.would_create_cycle(channel_id, target) {
                return Err(SoloBusError::RoutingCycleDetected {
                    from: channel_id.to_string(),
                    to: target.to_string(),
                });
            }
        }
        if let Some(channel) = self.channels.get_mut(channel_id) {
            channel.output_bus = bus_id;
            return Ok(());
        }
        Err(SoloBusError::ChannelNotFound {
            id: channel_id.to_string(),
        })
    }

    pub fn set_fx_send(
        &mut self,
        from: &ChannelId,
        to_fx: &ChannelId,
        level: f64,
    ) -> Result<(), SoloBusError> {
        if !self.channels.contains_key(from) {
            return Err(SoloBusError::ChannelNotFound {
                id: from.to_string(),
            });
        }
        if from == to_fx {
            return Err(SoloBusError::SelfRoutingNotAllowed {
                id: from.to_string(),
            });
        }
        Self::validate_send_level(from, to_fx, level)?;
        let fx_kind = self
            .channels
            .get(to_fx)
            .ok_or_else(|| SoloBusError::ChannelNotFound {
                id: to_fx.to_string(),
            })?
            .kind;
        if fx_kind != ChannelKind::FxReturn {
            return Err(SoloBusError::TargetNotFxReturn {
                from: from.to_string(),
                to: to_fx.to_string(),
            });
        }
        if self.would_create_cycle(from, to_fx) {
            return Err(SoloBusError::RoutingCycleDetected {
                from: from.to_string(),
                to: to_fx.to_string(),
            });
        }
        if let Some(channel) = self.channels.get_mut(from) {
            if level == 0.0 {
                channel.fx_sends.remove(to_fx);
            } else {
                channel.fx_sends.insert(to_fx.clone(), level);
            }
            return Ok(());
        }
        Err(SoloBusError::ChannelNotFound {
            id: from.to_string(),
        })
    }

    pub fn set_fader_db(&mut self, id: &ChannelId, fader_db: f64) -> Result<(), SoloBusError> {
        Self::validate_fader_db(id, fader_db)?;
        let channel = self
            .channels
            .get_mut(id)
            .ok_or_else(|| SoloBusError::ChannelNotFound { id: id.to_string() })?;
        channel.fader_db = fader_db;
        Ok(())
    }

    pub fn set_user_mute(&mut self, id: &ChannelId, muted: bool) -> Result<(), SoloBusError> {
        let channel = self
            .channels
            .get_mut(id)
            .ok_or_else(|| SoloBusError::ChannelNotFound { id: id.to_string() })?;
        channel.user_muted = muted;
        self.events.push(SoloBusEvent::UserMuteChanged {
            id: id.clone(),
            muted,
        });
        Ok(())
    }

    pub fn set_solo_safe(
        &mut self,
        id: &ChannelId,
        policy: SoloSafePolicy,
    ) -> Result<(), SoloBusError> {
        let channel = self
            .channels
            .get_mut(id)
            .ok_or_else(|| SoloBusError::ChannelNotFound { id: id.to_string() })?;
        channel.solo_safe = policy;
        self.events.push(SoloBusEvent::SoloSafeChanged {
            id: id.clone(),
            policy,
        });
        Ok(())
    }

    pub fn set_solo_mode(&mut self, mode: SoloMode) {
        if self.solo_mode != mode {
            let previous = self.solo_mode;
            self.solo_mode = mode;
            self.events.push(SoloBusEvent::SoloModeChanged {
                previous,
                current: mode,
            });
        }
    }

    pub fn set_selection_mode(&mut self, mode: SoloSelectionMode) {
        if self.selection_mode != mode {
            let previous = self.selection_mode;
            self.selection_mode = mode;
            self.events.push(SoloBusEvent::SelectionModeChanged {
                previous,
                current: mode,
            });
        }
    }

    pub fn toggle_solo(&mut self, id: &ChannelId) -> Result<bool, SoloBusError> {
        let channel = self
            .channels
            .get(id)
            .ok_or_else(|| SoloBusError::ChannelNotFound { id: id.to_string() })?;
        if channel.kind == ChannelKind::Master {
            return Err(SoloBusError::MasterCannotBeSoloed { id: id.to_string() });
        }

        if self.soloed.is_empty() {
            self.capture_snapshot();
        }

        let active = match self.selection_mode {
            SoloSelectionMode::Xor => {
                if self.soloed.len() == 1 && self.soloed.contains(id) {
                    self.soloed.clear();
                    false
                } else {
                    self.soloed.clear();
                    self.soloed.insert(id.clone());
                    true
                }
            }
            SoloSelectionMode::Latch => {
                if self.soloed.remove(id) {
                    false
                } else {
                    self.soloed.insert(id.clone());
                    true
                }
            }
        };

        self.events.push(SoloBusEvent::SoloToggled {
            id: id.clone(),
            active,
            selection_mode: self.selection_mode,
        });
        Ok(active)
    }

    pub fn set_solo(&mut self, id: &ChannelId, active: bool) -> Result<(), SoloBusError> {
        let channel = self
            .channels
            .get(id)
            .ok_or_else(|| SoloBusError::ChannelNotFound { id: id.to_string() })?;
        if channel.kind == ChannelKind::Master {
            return Err(SoloBusError::MasterCannotBeSoloed { id: id.to_string() });
        }

        if active && self.soloed.is_empty() {
            self.capture_snapshot();
        }

        if active {
            if self.selection_mode == SoloSelectionMode::Xor {
                self.soloed.clear();
            }
            self.soloed.insert(id.clone());
        } else {
            self.soloed.remove(id);
        }

        self.events.push(SoloBusEvent::SoloToggled {
            id: id.clone(),
            active,
            selection_mode: self.selection_mode,
        });
        Ok(())
    }

    pub fn clear_all_solo(&mut self) -> ClearSoloOutcome {
        if self.soloed.is_empty() {
            return ClearSoloOutcome::AlreadyClear;
        }
        let prior_solo_ids: Vec<String> = self.soloed.iter().map(|id| id.to_string()).collect();
        let restored_count = prior_solo_ids.len();
        self.soloed.clear();
        self.events.push(SoloBusEvent::ClearAllSolo {
            restored_count,
            prior_solo_ids: prior_solo_ids.clone(),
        });
        ClearSoloOutcome::Cleared {
            restored_count,
            prior_solo_ids,
        }
    }

    pub fn restore_last_snapshot(&mut self) -> Result<MixerEvaluation, SoloBusError> {
        let snapshot = self
            .last_snapshot
            .clone()
            .ok_or(SoloBusError::NoSnapshotAvailable)?;
        self.solo_mode = snapshot.solo_mode;
        self.selection_mode = snapshot.selection_mode;
        self.soloed = snapshot
            .captured_solo_ids
            .into_iter()
            .filter(|id| self.channels.contains_key(id))
            .collect();
        for (id, muted) in snapshot.captured_user_mutes {
            if let Some(channel) = self.channels.get_mut(&id) {
                channel.user_muted = muted;
            }
        }
        self.events.push(SoloBusEvent::SnapshotRestored {
            sequence: snapshot.sequence,
        });
        Ok(self.evaluate())
    }

    pub fn evaluate(&self) -> MixerEvaluation {
        let any_solo_active = !self.soloed.is_empty();
        let sip_muting_active = any_solo_active && self.solo_mode == SoloMode::Sip;

        let mut bus_path_protected = BTreeSet::new();
        let mut group_member_protected = BTreeSet::new();
        let mut fx_return_protected = BTreeSet::new();

        if sip_muting_active {
            let reverse_outputs = self.build_reverse_output_map();

            for solo_id in &self.soloed {
                self.mark_downstream_bus_path(solo_id, &mut bus_path_protected);
                if let Some(config) = self.channels.get(solo_id) {
                    if config.kind == ChannelKind::GroupBus {
                        self.mark_group_members(
                            solo_id,
                            &reverse_outputs,
                            &mut group_member_protected,
                        );
                    }
                }
            }

            let mut fx_seeds = BTreeSet::new();
            for id in self.soloed.iter().chain(group_member_protected.iter()) {
                if let Some(config) = self.channels.get(id) {
                    for (fx_id, level) in &config.fx_sends {
                        if *level > 0.0 && self.channels.contains_key(fx_id) {
                            fx_seeds.insert(fx_id.clone());
                        }
                    }
                }
            }

            for fx_id in fx_seeds {
                fx_return_protected.insert(fx_id.clone());
                self.mark_downstream_bus_path(&fx_id, &mut bus_path_protected);
            }
        }

        let listen_active =
            any_solo_active && matches!(self.solo_mode, SoloMode::Afl | SoloMode::Pfl);
        let global_tap = match (listen_active, self.solo_mode) {
            (true, SoloMode::Afl) => ListenTapPoint::AfterFader,
            (true, SoloMode::Pfl) => ListenTapPoint::PreFader,
            _ => ListenTapPoint::None,
        };

        let mut channel_evals = BTreeMap::new();
        let mut main_mix_audible_ids = BTreeSet::new();
        let mut listen_bus_audible_ids = BTreeSet::new();

        for (id, config) in &self.channels {
            let explicit_solo = self.soloed.contains(id);
            let solo_safe = config.solo_safe == SoloSafePolicy::Enabled;
            let in_bus_path = bus_path_protected.contains(id);
            let in_group_members = group_member_protected.contains(id);
            let in_fx_return = fx_return_protected.contains(id);

            let implicit_sip_muted = if sip_muting_active {
                config.kind != ChannelKind::Master
                    && !explicit_solo
                    && !solo_safe
                    && !in_bus_path
                    && !in_group_members
                    && !in_fx_return
            } else {
                false
            };

            let effective_muted = config.user_muted || implicit_sip_muted;
            let fader_open = config.fader_db > -96.0;
            let main_mix_audible = !effective_muted && fader_open;

            let (listen_tap, monitor_route, listen_bus_audible) = if listen_active && explicit_solo
            {
                let audible = match self.solo_mode {
                    SoloMode::Pfl => true,
                    SoloMode::Afl => !config.user_muted && fader_open,
                    SoloMode::Sip => false,
                };
                (global_tap, MonitorBusRoute::ListenBus, audible)
            } else {
                (ListenTapPoint::None, MonitorBusRoute::MainMix, false)
            };

            if main_mix_audible {
                main_mix_audible_ids.insert(id.clone());
            }
            if listen_bus_audible {
                listen_bus_audible_ids.insert(id.clone());
            }

            channel_evals.insert(
                id.clone(),
                ChannelEvaluation {
                    id: id.clone(),
                    kind: config.kind,
                    explicit_solo,
                    solo_safe,
                    user_muted: config.user_muted,
                    implicit_sip_muted,
                    effective_muted,
                    bus_path_protected: in_bus_path,
                    group_member_protected: in_group_members,
                    fx_return_protected: in_fx_return,
                    listen_tap,
                    monitor_route,
                    main_mix_audible,
                    listen_bus_audible,
                },
            );
        }

        let listen_bus = ListenBusState {
            active: listen_active,
            mode: self.solo_mode,
            tap_point: global_tap,
            active_channels: if listen_active {
                self.soloed.clone()
            } else {
                BTreeSet::new()
            },
            dim_main_mix_db: if listen_active { -12.0 } else { 0.0 },
        };

        MixerEvaluation {
            solo_mode: self.solo_mode,
            selection_mode: self.selection_mode,
            any_solo_active,
            sip_muting_active,
            listen_bus,
            channels: channel_evals,
            main_mix_audible_ids,
            listen_bus_audible_ids,
        }
    }

    fn capture_snapshot(&mut self) {
        self.sequence += 1;
        let captured_user_mutes = self
            .channels
            .iter()
            .map(|(id, config)| (id.clone(), config.user_muted))
            .collect();
        self.last_snapshot = Some(SoloSnapshot {
            captured_solo_ids: self.soloed.clone(),
            captured_user_mutes,
            solo_mode: self.solo_mode,
            selection_mode: self.selection_mode,
            sequence: self.sequence,
        });
    }

    fn build_reverse_output_map(&self) -> BTreeMap<ChannelId, Vec<ChannelId>> {
        let mut map: BTreeMap<ChannelId, Vec<ChannelId>> = BTreeMap::new();
        for (id, config) in &self.channels {
            if let Some(bus_id) = &config.output_bus {
                map.entry(bus_id.clone()).or_default().push(id.clone());
            }
        }
        map
    }

    fn mark_downstream_bus_path(&self, start: &ChannelId, protected: &mut BTreeSet<ChannelId>) {
        let mut current = self.channels.get(start).and_then(|c| c.output_bus.clone());
        let mut visited = BTreeSet::new();
        while let Some(bus_id) = current {
            if !visited.insert(bus_id.clone()) {
                break;
            }
            if !self.channels.contains_key(&bus_id) {
                break;
            }
            protected.insert(bus_id.clone());
            current = self
                .channels
                .get(&bus_id)
                .and_then(|c| c.output_bus.clone());
        }
    }

    fn mark_group_members(
        &self,
        group_id: &ChannelId,
        reverse_outputs: &BTreeMap<ChannelId, Vec<ChannelId>>,
        protected: &mut BTreeSet<ChannelId>,
    ) {
        let mut stack = Vec::new();
        let mut visited = BTreeSet::new();
        if let Some(children) = reverse_outputs.get(group_id) {
            for child in children {
                stack.push(child.clone());
            }
        }
        while let Some(current) = stack.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            protected.insert(current.clone());
            if let Some(children) = reverse_outputs.get(&current) {
                for child in children {
                    stack.push(child.clone());
                }
            }
        }
    }

    fn would_create_cycle(&self, from: &ChannelId, to: &ChannelId) -> bool {
        let mut stack = vec![to.clone()];
        let mut visited = BTreeSet::new();
        while let Some(node) = stack.pop() {
            if &node == from {
                return true;
            }
            if !visited.insert(node.clone()) {
                continue;
            }
            if let Some(config) = self.channels.get(&node) {
                if let Some(next_bus) = &config.output_bus {
                    stack.push(next_bus.clone());
                }
                for fx_id in config.fx_sends.keys() {
                    stack.push(fx_id.clone());
                }
            }
        }
        false
    }

    fn validate_fader_db(id: &ChannelId, fader_db: f64) -> Result<(), SoloBusError> {
        if !fader_db.is_finite() || !(-96.0..=12.0).contains(&fader_db) {
            return Err(SoloBusError::InvalidFaderDb { id: id.to_string() });
        }
        Ok(())
    }

    fn validate_send_level(
        from: &ChannelId,
        to: &ChannelId,
        level: f64,
    ) -> Result<(), SoloBusError> {
        if !level.is_finite() || !(0.0..=1.0).contains(&level) {
            return Err(SoloBusError::InvalidSendLevel {
                from: from.to_string(),
                to: to.to_string(),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
