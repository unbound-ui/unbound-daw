use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CONSOLE_CHANNELS: usize = 512;
const MAX_UNDO_SNAPSHOTS: usize = 64;
const MAX_AUDIT_ENTRIES: usize = 256;
const MIN_GAIN_DB_TENTHS: i32 = -900;
const MAX_GAIN_DB_TENTHS: i32 = 120;
const MIN_DIM_DB_TENTHS: i32 = -400;
const MAX_DIM_DB_TENTHS: i32 = -60;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct BusId(pub u32);

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum ChannelKind {
    Audio,
    Instrument,
    AuxReturn,
    VcaGroup,
    Subgroup,
    Master,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SoloMode {
    SoloInPlace,
    PreFaderListen,
    AfterFaderListen,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SoloClearScope {
    AllChannels,
    NonSafeOnly,
    CurrentBank(u16),
    SelectedOnly,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum MonitorBusRoute {
    MainMix,
    PflBus,
    AflBus,
    DimmedMain,
    Muted,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum IsolationVerdict {
    ActiveUnmuted,
    ActiveSoloDefeat,
    MutedByOtherSolo,
    IsolatedFromAuxSend,
    ExplicitlyMuted,
    MonitorBypassed,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AuxSendTap {
    PreFader,
    PostFader,
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SoloDefeatState {
    Idle,
    SoloActive,
    SoloWithDefeat,
    MonitorBypassed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SoloDefeatError {
    EmptyBusId,
    DuplicateChannel {
        channel_id: u32,
    },
    UnknownChannel {
        channel_id: u32,
    },
    UnknownAuxReturn {
        aux_bus_id: u32,
    },
    SelfRoutingCycle {
        channel_id: u32,
    },
    InvalidAuxSendTarget {
        source_id: u32,
        target_id: u32,
    },
    MasterCannotBeSoloed {
        channel_id: u32,
    },
    StateTransitionRejected {
        reason: String,
    },
    CapacityExceeded {
        limit: usize,
        actual: usize,
    },
    InvalidGainDb {
        channel_id: u32,
        gain_db_tenths: i32,
    },
    InvalidDimAttenuation {
        attenuation_db_tenths: i32,
    },
    EmptyUndoStack,
}

impl fmt::Display for SoloDefeatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBusId => write!(f, "总线编号不能为零"),
            Self::DuplicateChannel { channel_id } => {
                write!(f, "通道编号 {} 已存在，禁止重复注册", channel_id)
            }
            Self::UnknownChannel { channel_id } => {
                write!(f, "未找到编号为 {} 的控台通道", channel_id)
            }
            Self::UnknownAuxReturn { aux_bus_id } => {
                write!(f, "未找到编号为 {} 的辅助返回总线", aux_bus_id)
            }
            Self::SelfRoutingCycle { channel_id } => {
                write!(f, "通道 {} 禁止向自身建立辅助发送回环", channel_id)
            }
            Self::InvalidAuxSendTarget {
                source_id,
                target_id,
            } => {
                write!(
                    f,
                    "通道 {} 的辅助发送目标 {} 不是有效的辅助返回总线",
                    source_id, target_id
                )
            }
            Self::MasterCannotBeSoloed { channel_id } => {
                write!(f, "主总线通道 {} 禁止进入独奏状态", channel_id)
            }
            Self::StateTransitionRejected { reason } => {
                write!(f, "独奏隔离状态迁移被拒绝：{}", reason)
            }
            Self::CapacityExceeded { limit, actual } => {
                write!(f, "控台通道数量超出上限：上限 {}，当前 {}", limit, actual)
            }
            Self::InvalidGainDb {
                channel_id,
                gain_db_tenths,
            } => {
                write!(
                    f,
                    "通道 {} 的增益值 {}（十分之一分贝）超出合法范围",
                    channel_id, gain_db_tenths
                )
            }
            Self::InvalidDimAttenuation {
                attenuation_db_tenths,
            } => {
                write!(
                    f,
                    "监听衰减值 {}（十分之一分贝）超出合法范围",
                    attenuation_db_tenths
                )
            }
            Self::EmptyUndoStack => write!(f, "独奏快照回退栈为空，无法恢复"),
        }
    }
}

impl Error for SoloDefeatError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuxSendRoute {
    pub target_aux_id: BusId,
    pub tap: AuxSendTap,
    pub send_level_db_tenths: i32,
    pub enabled: bool,
    pub follow_channel_mute: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelStrip {
    pub id: BusId,
    pub label: String,
    pub bank_id: u16,
    pub kind: ChannelKind,
    pub muted: bool,
    pub soloed: bool,
    pub solo_defeat: bool,
    pub solo_safe_locked: bool,
    pub fader_db_tenths: i32,
    pub aux_sends: BTreeMap<BusId, AuxSendRoute>,
    pub feeds_master: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SoloSnapshot {
    pub soloed_ids: BTreeSet<BusId>,
    pub solo_defeat_ids: BTreeSet<BusId>,
    pub mode: SoloMode,
    pub monitor_bypass: bool,
    pub dim_active: bool,
    pub dim_attenuation_db_tenths: i32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelEvaluation {
    pub id: BusId,
    pub kind: ChannelKind,
    pub verdict: IsolationVerdict,
    pub audible_on_main: bool,
    pub audible_on_monitor: bool,
    pub monitor_route: MonitorBusRoute,
    pub effective_gain_db_tenths: Option<i32>,
    pub active_aux_sends: BTreeSet<BusId>,
    pub blocked_aux_sends: BTreeSet<BusId>,
    pub contributed_to_aux_return: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MixerEvaluation {
    pub any_solo_active: bool,
    pub mode: SoloMode,
    pub monitor_bypass: bool,
    pub dim_active: bool,
    pub active_solo_count: usize,
    pub solo_defeat_count: usize,
    pub isolated_aux_return_ids: BTreeSet<BusId>,
    pub unmuted_channel_ids: BTreeSet<BusId>,
    pub muted_by_solo_ids: BTreeSet<BusId>,
    pub channels: BTreeMap<BusId, ChannelEvaluation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TransitionRecord {
    pub step: u64,
    pub event_label: String,
    pub solo_count_before: usize,
    pub solo_count_after: usize,
    pub monitor_bypass_after: bool,
}

#[derive(Clone, Debug)]
pub struct SoloDefeatConsole {
    channels: BTreeMap<BusId, ChannelStrip>,
    mode: SoloMode,
    monitor_bypass: bool,
    dim_active: bool,
    dim_attenuation_db_tenths: i32,
    selected_ids: BTreeSet<BusId>,
    undo_stack: Vec<SoloSnapshot>,
    audit_log: Vec<TransitionRecord>,
    step_counter: u64,
}

impl SoloDefeatConsole {
    pub fn new(mode: SoloMode) -> Self {
        Self {
            channels: BTreeMap::new(),
            mode,
            monitor_bypass: false,
            dim_active: false,
            dim_attenuation_db_tenths: -200,
            selected_ids: BTreeSet::new(),
            undo_stack: Vec::new(),
            audit_log: Vec::new(),
            step_counter: 0,
        }
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }

    pub fn audit_log(&self) -> &[TransitionRecord] {
        &self.audit_log
    }

    pub fn snapshot(&self) -> SoloSnapshot {
        let mut soloed_ids = BTreeSet::new();
        let mut solo_defeat_ids = BTreeSet::new();
        for (id, strip) in &self.channels {
            if strip.soloed {
                soloed_ids.insert(*id);
            }
            if strip.solo_defeat {
                solo_defeat_ids.insert(*id);
            }
        }
        SoloSnapshot {
            soloed_ids,
            solo_defeat_ids,
            mode: self.mode,
            monitor_bypass: self.monitor_bypass,
            dim_active: self.dim_active,
            dim_attenuation_db_tenths: self.dim_attenuation_db_tenths,
        }
    }

    pub fn current_state(&self) -> SoloDefeatState {
        if self.monitor_bypass {
            return SoloDefeatState::MonitorBypassed;
        }
        let any_solo = self.channels.values().any(|strip| strip.soloed);
        if !any_solo {
            return SoloDefeatState::Idle;
        }
        let any_defeat = self.channels.values().any(|strip| strip.solo_defeat);
        if any_defeat {
            SoloDefeatState::SoloWithDefeat
        } else {
            SoloDefeatState::SoloActive
        }
    }

    pub fn register_channel(&mut self, strip: ChannelStrip) -> Result<(), SoloDefeatError> {
        if strip.id.0 == 0 {
            return Err(SoloDefeatError::EmptyBusId);
        }
        if self.channels.len() >= MAX_CONSOLE_CHANNELS {
            return Err(SoloDefeatError::CapacityExceeded {
                limit: MAX_CONSOLE_CHANNELS,
                actual: self.channels.len().saturating_add(1),
            });
        }
        if self.channels.contains_key(&strip.id) {
            return Err(SoloDefeatError::DuplicateChannel {
                channel_id: strip.id.0,
            });
        }
        if strip.fader_db_tenths < MIN_GAIN_DB_TENTHS || strip.fader_db_tenths > MAX_GAIN_DB_TENTHS
        {
            return Err(SoloDefeatError::InvalidGainDb {
                channel_id: strip.id.0,
                gain_db_tenths: strip.fader_db_tenths,
            });
        }
        if strip.kind == ChannelKind::Master && strip.soloed {
            return Err(SoloDefeatError::MasterCannotBeSoloed {
                channel_id: strip.id.0,
            });
        }
        if strip.aux_sends.contains_key(&strip.id) {
            return Err(SoloDefeatError::SelfRoutingCycle {
                channel_id: strip.id.0,
            });
        }
        self.channels.insert(strip.id, strip);
        Ok(())
    }

    pub fn set_aux_send(
        &mut self,
        source_id: BusId,
        route: AuxSendRoute,
    ) -> Result<(), SoloDefeatError> {
        if source_id.0 == 0 || route.target_aux_id.0 == 0 {
            return Err(SoloDefeatError::EmptyBusId);
        }
        if source_id == route.target_aux_id {
            return Err(SoloDefeatError::SelfRoutingCycle {
                channel_id: source_id.0,
            });
        }
        if route.send_level_db_tenths < MIN_GAIN_DB_TENTHS
            || route.send_level_db_tenths > MAX_GAIN_DB_TENTHS
        {
            return Err(SoloDefeatError::InvalidGainDb {
                channel_id: source_id.0,
                gain_db_tenths: route.send_level_db_tenths,
            });
        }
        let target_kind = self
            .channels
            .get(&route.target_aux_id)
            .map(|c| c.kind)
            .ok_or(SoloDefeatError::UnknownAuxReturn {
                aux_bus_id: route.target_aux_id.0,
            })?;
        if target_kind != ChannelKind::AuxReturn {
            return Err(SoloDefeatError::InvalidAuxSendTarget {
                source_id: source_id.0,
                target_id: route.target_aux_id.0,
            });
        }
        let source = self
            .channels
            .get_mut(&source_id)
            .ok_or(SoloDefeatError::UnknownChannel {
                channel_id: source_id.0,
            })?;
        source.aux_sends.insert(route.target_aux_id, route);
        Ok(())
    }

    pub fn set_solo(
        &mut self,
        id: BusId,
        active: bool,
    ) -> Result<SoloDefeatState, SoloDefeatError> {
        let before = self.active_solo_count();
        let kind = self
            .channels
            .get(&id)
            .map(|c| c.kind)
            .ok_or(SoloDefeatError::UnknownChannel { channel_id: id.0 })?;
        if kind == ChannelKind::Master && active {
            return Err(SoloDefeatError::MasterCannotBeSoloed { channel_id: id.0 });
        }
        if let Some(strip) = self.channels.get_mut(&id) {
            strip.soloed = active;
        }
        let after = self.active_solo_count();
        self.record_transition("切换独奏状态", before, after);
        Ok(self.current_state())
    }

    pub fn set_solo_defeat(
        &mut self,
        id: BusId,
        enabled: bool,
    ) -> Result<SoloDefeatState, SoloDefeatError> {
        let before = self.active_solo_count();
        let strip = self
            .channels
            .get_mut(&id)
            .ok_or(SoloDefeatError::UnknownChannel { channel_id: id.0 })?;
        if strip.solo_safe_locked && !enabled {
            return Err(SoloDefeatError::StateTransitionRejected {
                reason: "通道已启用独奏安全锁定，无法解除隔离".to_string(),
            });
        }
        strip.solo_defeat = enabled;
        let after = self.active_solo_count();
        self.record_transition("切换独奏免疫状态", before, after);
        Ok(self.current_state())
    }

    pub fn set_mute(&mut self, id: BusId, muted: bool) -> Result<(), SoloDefeatError> {
        let strip = self
            .channels
            .get_mut(&id)
            .ok_or(SoloDefeatError::UnknownChannel { channel_id: id.0 })?;
        strip.muted = muted;
        Ok(())
    }

    pub fn set_selected(&mut self, id: BusId, selected: bool) -> Result<(), SoloDefeatError> {
        if !self.channels.contains_key(&id) {
            return Err(SoloDefeatError::UnknownChannel { channel_id: id.0 });
        }
        if selected {
            self.selected_ids.insert(id);
        } else {
            self.selected_ids.remove(&id);
        }
        Ok(())
    }

    pub fn set_mode(&mut self, mode: SoloMode) -> Result<SoloDefeatState, SoloDefeatError> {
        let before = self.active_solo_count();
        self.mode = mode;
        let after = self.active_solo_count();
        self.record_transition("切换独奏监听模式", before, after);
        Ok(self.current_state())
    }

    pub fn set_monitor_bypass(&mut self, bypass: bool) -> Result<SoloDefeatState, SoloDefeatError> {
        let before = self.active_solo_count();
        self.monitor_bypass = bypass;
        let after = self.active_solo_count();
        self.record_transition("切换监听旁通状态", before, after);
        Ok(self.current_state())
    }

    pub fn set_dim(
        &mut self,
        active: bool,
        attenuation_db_tenths: i32,
    ) -> Result<(), SoloDefeatError> {
        if attenuation_db_tenths < MIN_DIM_DB_TENTHS || attenuation_db_tenths > MAX_DIM_DB_TENTHS {
            return Err(SoloDefeatError::InvalidDimAttenuation {
                attenuation_db_tenths,
            });
        }
        self.dim_active = active;
        self.dim_attenuation_db_tenths = attenuation_db_tenths;
        Ok(())
    }

    pub fn clear_solo(&mut self, scope: SoloClearScope) -> Result<usize, SoloDefeatError> {
        let before = self.active_solo_count();
        if before > 0 {
            let snap = self.snapshot();
            self.push_snapshot(snap);
        }
        let mut cleared = 0usize;
        for (id, strip) in &mut self.channels {
            if !strip.soloed {
                continue;
            }
            let should_clear = match scope {
                SoloClearScope::AllChannels => true,
                SoloClearScope::NonSafeOnly => !strip.solo_safe_locked,
                SoloClearScope::CurrentBank(bank) => strip.bank_id == bank,
                SoloClearScope::SelectedOnly => self.selected_ids.contains(id),
            };
            if should_clear {
                strip.soloed = false;
                cleared = cleared.saturating_add(1);
            }
        }
        let after = self.active_solo_count();
        self.record_transition("执行独奏清除", before, after);
        Ok(cleared)
    }

    pub fn restore_last_snapshot(&mut self) -> Result<SoloDefeatState, SoloDefeatError> {
        let snap = self
            .undo_stack
            .pop()
            .ok_or(SoloDefeatError::EmptyUndoStack)?;
        let before = self.active_solo_count();
        for (id, strip) in &mut self.channels {
            strip.soloed = snap.soloed_ids.contains(id);
            strip.solo_defeat = snap.solo_defeat_ids.contains(id);
        }
        self.mode = snap.mode;
        self.monitor_bypass = snap.monitor_bypass;
        self.dim_active = snap.dim_active;
        self.dim_attenuation_db_tenths = snap.dim_attenuation_db_tenths;
        let after = self.active_solo_count();
        self.record_transition("恢复独奏快照", before, after);
        Ok(self.current_state())
    }

    pub fn evaluate(&self) -> Result<MixerEvaluation, SoloDefeatError> {
        let soloed_ids: BTreeSet<BusId> = self
            .channels
            .iter()
            .filter_map(|(id, strip)| if strip.soloed { Some(*id) } else { None })
            .collect();
        let any_solo_active = !soloed_ids.is_empty();
        let mut isolated_aux_return_ids = BTreeSet::new();
        let mut unmuted_channel_ids = BTreeSet::new();
        let mut muted_by_solo_ids = BTreeSet::new();
        let mut aux_feed_flags: BTreeMap<BusId, bool> = BTreeMap::new();
        let mut evaluations = BTreeMap::new();

        for (id, strip) in &self.channels {
            let mut active_aux_sends = BTreeSet::new();
            let mut blocked_aux_sends = BTreeSet::new();

            let (verdict, audible_on_main, audible_on_monitor, monitor_route) =
                if strip.kind == ChannelKind::Master {
                    if strip.muted {
                        (
                            IsolationVerdict::ExplicitlyMuted,
                            false,
                            false,
                            MonitorBusRoute::Muted,
                        )
                    } else if self.monitor_bypass {
                        (
                            IsolationVerdict::MonitorBypassed,
                            true,
                            true,
                            MonitorBusRoute::MainMix,
                        )
                    } else if self.dim_active {
                        (
                            IsolationVerdict::ActiveUnmuted,
                            true,
                            true,
                            MonitorBusRoute::DimmedMain,
                        )
                    } else {
                        (
                            IsolationVerdict::ActiveUnmuted,
                            true,
                            true,
                            MonitorBusRoute::MainMix,
                        )
                    }
                } else if strip.muted {
                    (
                        IsolationVerdict::ExplicitlyMuted,
                        false,
                        false,
                        MonitorBusRoute::Muted,
                    )
                } else if !any_solo_active {
                    let route = if self.dim_active && !self.monitor_bypass {
                        MonitorBusRoute::DimmedMain
                    } else {
                        MonitorBusRoute::MainMix
                    };
                    let v = if self.monitor_bypass {
                        IsolationVerdict::MonitorBypassed
                    } else {
                        IsolationVerdict::ActiveUnmuted
                    };
                    (v, strip.feeds_master, true, route)
                } else {
                    match self.mode {
                        SoloMode::SoloInPlace => {
                            if self.monitor_bypass {
                                (
                                    IsolationVerdict::MonitorBypassed,
                                    strip.feeds_master,
                                    true,
                                    MonitorBusRoute::MainMix,
                                )
                            } else if strip.soloed {
                                (
                                    IsolationVerdict::ActiveUnmuted,
                                    strip.feeds_master,
                                    true,
                                    MonitorBusRoute::MainMix,
                                )
                            } else if strip.solo_defeat {
                                if strip.kind == ChannelKind::AuxReturn {
                                    isolated_aux_return_ids.insert(*id);
                                }
                                (
                                    IsolationVerdict::ActiveSoloDefeat,
                                    strip.feeds_master,
                                    true,
                                    MonitorBusRoute::MainMix,
                                )
                            } else {
                                muted_by_solo_ids.insert(*id);
                                (
                                    IsolationVerdict::MutedByOtherSolo,
                                    false,
                                    false,
                                    MonitorBusRoute::Muted,
                                )
                            }
                        }
                        SoloMode::PreFaderListen | SoloMode::AfterFaderListen => {
                            let listen_route = if self.mode == SoloMode::PreFaderListen {
                                MonitorBusRoute::PflBus
                            } else {
                                MonitorBusRoute::AflBus
                            };
                            if self.monitor_bypass {
                                (
                                    IsolationVerdict::MonitorBypassed,
                                    strip.feeds_master,
                                    true,
                                    MonitorBusRoute::MainMix,
                                )
                            } else if strip.soloed {
                                (
                                    IsolationVerdict::ActiveUnmuted,
                                    strip.feeds_master,
                                    true,
                                    listen_route,
                                )
                            } else if strip.solo_defeat && strip.kind == ChannelKind::AuxReturn {
                                isolated_aux_return_ids.insert(*id);
                                (
                                    IsolationVerdict::ActiveSoloDefeat,
                                    strip.feeds_master,
                                    true,
                                    listen_route,
                                )
                            } else {
                                let fallback_route = if self.dim_active {
                                    MonitorBusRoute::DimmedMain
                                } else {
                                    MonitorBusRoute::Muted
                                };
                                (
                                    IsolationVerdict::IsolatedFromAuxSend,
                                    strip.feeds_master,
                                    self.dim_active,
                                    fallback_route,
                                )
                            }
                        }
                    }
                };

            for (target_id, route) in &strip.aux_sends {
                if !route.enabled {
                    blocked_aux_sends.insert(*target_id);
                    continue;
                }
                let blocked_by_mute = strip.muted && route.follow_channel_mute;
                let blocked_by_solo = any_solo_active
                    && !self.monitor_bypass
                    && !strip.soloed
                    && !strip.solo_defeat
                    && route.tap == AuxSendTap::PostFader;
                let blocked_by_pre_mute = blocked_by_mute
                    && route.tap == AuxSendTap::PreFader
                    && route.follow_channel_mute;
                if blocked_by_mute || blocked_by_solo || blocked_by_pre_mute {
                    blocked_aux_sends.insert(*target_id);
                } else {
                    active_aux_sends.insert(*target_id);
                    aux_feed_flags.insert(*target_id, true);
                }
            }

            if audible_on_main || audible_on_monitor {
                unmuted_channel_ids.insert(*id);
            }

            let effective_gain_db_tenths = if !audible_on_monitor {
                None
            } else if monitor_route == MonitorBusRoute::DimmedMain {
                Some(
                    strip
                        .fader_db_tenths
                        .saturating_add(self.dim_attenuation_db_tenths)
                        .clamp(MIN_GAIN_DB_TENTHS, MAX_GAIN_DB_TENTHS),
                )
            } else {
                Some(strip.fader_db_tenths)
            };

            evaluations.insert(
                *id,
                ChannelEvaluation {
                    id: *id,
                    kind: strip.kind,
                    verdict,
                    audible_on_main,
                    audible_on_monitor,
                    monitor_route,
                    effective_gain_db_tenths,
                    active_aux_sends,
                    blocked_aux_sends,
                    contributed_to_aux_return: false,
                },
            );
        }

        for (aux_id, fed) in aux_feed_flags {
            if let Some(ev) = evaluations.get_mut(&aux_id) {
                ev.contributed_to_aux_return = fed;
            }
        }

        let solo_defeat_count = self.channels.values().filter(|c| c.solo_defeat).count();
        let eval = MixerEvaluation {
            any_solo_active,
            mode: self.mode,
            monitor_bypass: self.monitor_bypass,
            dim_active: self.dim_active,
            active_solo_count: soloed_ids.len(),
            solo_defeat_count,
            isolated_aux_return_ids,
            unmuted_channel_ids,
            muted_by_solo_ids,
            channels: evaluations,
        };
        self.verify_invariants(&eval)?;
        Ok(eval)
    }

    pub fn verify_invariants(&self, eval: &MixerEvaluation) -> Result<(), SoloDefeatError> {
        if eval.channels.len() != self.channels.len() {
            return Err(SoloDefeatError::StateTransitionRejected {
                reason: "评估结果与注册通道数量不一致".to_string(),
            });
        }
        for (id, strip) in &self.channels {
            if strip.kind == ChannelKind::Master && strip.soloed {
                return Err(SoloDefeatError::MasterCannotBeSoloed { channel_id: id.0 });
            }
            let ev = eval
                .channels
                .get(id)
                .ok_or(SoloDefeatError::UnknownChannel { channel_id: id.0 })?;
            if !ev.active_aux_sends.is_disjoint(&ev.blocked_aux_sends) {
                return Err(SoloDefeatError::StateTransitionRejected {
                    reason: format!("通道 {} 的辅助发送存在同时放行与阻断的冲突", id.0),
                });
            }
            if eval.any_solo_active
                && eval.mode == SoloMode::SoloInPlace
                && !eval.monitor_bypass
                && strip.kind != ChannelKind::Master
                && !strip.soloed
                && !strip.solo_defeat
                && ev.audible_on_main
            {
                return Err(SoloDefeatError::StateTransitionRejected {
                    reason: format!("SIP 独奏期间非免疫通道 {} 未被隔离静音", id.0),
                });
            }
            if eval.any_solo_active
                && strip.kind == ChannelKind::AuxReturn
                && strip.solo_defeat
                && !strip.muted
                && ev.verdict == IsolationVerdict::MutedByOtherSolo
            {
                return Err(SoloDefeatError::StateTransitionRejected {
                    reason: format!("已开启独奏免疫的辅助返回总线 {} 被错误静音", id.0),
                });
            }
        }
        Ok(())
    }

    fn active_solo_count(&self) -> usize {
        self.channels.values().filter(|c| c.soloed).count()
    }

    fn push_snapshot(&mut self, snap: SoloSnapshot) {
        if self.undo_stack.len() >= MAX_UNDO_SNAPSHOTS {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
    }

    fn record_transition(&mut self, label: &str, before: usize, after: usize) {
        self.step_counter = self.step_counter.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(TransitionRecord {
            step: self.step_counter,
            event_label: label.to_string(),
            solo_count_before: before,
            solo_count_after: after,
            monitor_bypass_after: self.monitor_bypass,
        });
    }
}

#[cfg(test)]
mod tests;
