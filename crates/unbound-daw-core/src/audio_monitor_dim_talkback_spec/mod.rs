use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const MAX_MONITOR_BUSES: usize = 32;
const MAX_CUE_BUSES: usize = 32;
const MIN_DIM_DB: f64 = -60.0;
const MAX_DIM_DB: f64 = 0.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_LEVEL_DB: f64 = -120.0;
const MAX_LEVEL_DB: f64 = 12.0;
const MIN_TALKBACK_GAIN_DB: f64 = -48.0;
const MAX_TALKBACK_GAIN_DB: f64 = 24.0;
const SILENCE_FLOOR_DB: f64 = -120.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonitorBusRole {
    Main,
    Alt,
    Sub,
    Nearfield,
    Headphones,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MonoFoldMode {
    Stereo,
    MonoSum,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
    PolarityInvertRight,
}

impl MonoFoldMode {
    pub fn next_mode(self) -> Self {
        match self {
            Self::Stereo => Self::MonoSum,
            Self::MonoSum => Self::LeftOnly,
            Self::LeftOnly => Self::RightOnly,
            Self::RightOnly => Self::MidOnly,
            Self::MidOnly => Self::SideOnly,
            Self::SideOnly => Self::PolarityInvertRight,
            Self::PolarityInvertRight => Self::Stereo,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TalkbackMode {
    Off,
    Momentary,
    Latched,
    AutoOnStop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TalkbackTarget {
    AllCues,
    CueBus(u32),
    MonitorBus(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportActivity {
    Stopped,
    Playing,
    Recording,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MonitorError {
    EmptyBusList,
    DuplicateMonitorBus { id: u32 },
    DuplicateCueBus { id: u32 },
    UnknownMonitorBus { id: u32 },
    UnknownCueBus { id: u32 },
    CapacityExceeded { label: &'static str, max: usize },
    InvalidDimAttenuationDb { value: f64 },
    InvalidGainDb { label: &'static str, value: f64 },
    InvalidTalkbackTarget,
    NoActiveMonitorBus,
}

impl fmt::Display for MonitorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBusList => write!(f, "监听输出总线列表不能为空"),
            Self::DuplicateMonitorBus { id } => write!(f, "监听输出总线编号重复：{id}"),
            Self::DuplicateCueBus { id } => write!(f, "返听提示总线编号重复：{id}"),
            Self::UnknownMonitorBus { id } => write!(f, "未找到监听输出总线：{id}"),
            Self::UnknownCueBus { id } => write!(f, "未找到返听提示总线：{id}"),
            Self::CapacityExceeded { label, max } => {
                write!(f, "{label}数量超出上限：{max}")
            }
            Self::InvalidDimAttenuationDb { value } => {
                write!(f, "衰减分贝值超出允许范围：{value:.2} dB")
            }
            Self::InvalidGainDb { label, value } => {
                write!(f, "{label}分贝值超出允许范围：{value:.2} dB")
            }
            Self::InvalidTalkbackTarget => write!(f, "对讲目标总线配置无效"),
            Self::NoActiveMonitorBus => write!(f, "当前没有可用的监听输出总线"),
        }
    }
}

impl Error for MonitorError {}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorBusConfig {
    pub id: u32,
    pub role: MonitorBusRole,
    pub trim_db: f64,
    pub dim_override_db: Option<f64>,
    pub allow_talkback_dim: bool,
    pub allow_mono: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueBusConfig {
    pub id: u32,
    pub trim_db: f64,
    pub dim_on_talkback_db: f64,
    pub talkback_inject_db: f64,
    pub mute_independent: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorMatrixConfig {
    pub monitor_buses: Vec<MonitorBusConfig>,
    pub cue_buses: Vec<CueBusConfig>,
    pub default_dim_db: f64,
    pub talkback_auto_dim_db: f64,
    pub talkback_mic_gain_db: f64,
    pub auto_talkback_on_stop: bool,
    pub exclusive_monitor_select: bool,
}

impl Default for MonitorMatrixConfig {
    fn default() -> Self {
        Self {
            monitor_buses: vec![
                MonitorBusConfig {
                    id: 1,
                    role: MonitorBusRole::Main,
                    trim_db: 0.0,
                    dim_override_db: None,
                    allow_talkback_dim: true,
                    allow_mono: true,
                },
                MonitorBusConfig {
                    id: 2,
                    role: MonitorBusRole::Alt,
                    trim_db: 0.0,
                    dim_override_db: Some(-18.0),
                    allow_talkback_dim: true,
                    allow_mono: true,
                },
            ],
            cue_buses: vec![CueBusConfig {
                id: 101,
                trim_db: 0.0,
                dim_on_talkback_db: -15.0,
                talkback_inject_db: 0.0,
                mute_independent: true,
            }],
            default_dim_db: -20.0,
            talkback_auto_dim_db: -18.0,
            talkback_mic_gain_db: 0.0,
            auto_talkback_on_stop: true,
            exclusive_monitor_select: true,
        }
    }
}

impl MonitorMatrixConfig {
    pub fn validate(&self) -> Result<(), MonitorError> {
        if self.monitor_buses.is_empty() {
            return Err(MonitorError::EmptyBusList);
        }
        if self.monitor_buses.len() > MAX_MONITOR_BUSES {
            return Err(MonitorError::CapacityExceeded {
                label: "监听输出总线",
                max: MAX_MONITOR_BUSES,
            });
        }
        if self.cue_buses.len() > MAX_CUE_BUSES {
            return Err(MonitorError::CapacityExceeded {
                label: "返听提示总线",
                max: MAX_CUE_BUSES,
            });
        }
        validate_dim_db(self.default_dim_db)?;
        validate_dim_db(self.talkback_auto_dim_db)?;
        validate_gain_db(
            "对讲话筒增益",
            self.talkback_mic_gain_db,
            MIN_TALKBACK_GAIN_DB,
            MAX_TALKBACK_GAIN_DB,
        )?;

        let mut seen_monitors = BTreeSet::new();
        for bus in &self.monitor_buses {
            if !seen_monitors.insert(bus.id) {
                return Err(MonitorError::DuplicateMonitorBus { id: bus.id });
            }
            validate_gain_db("监听总线微调", bus.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
            if let Some(dim_db) = bus.dim_override_db {
                validate_dim_db(dim_db)?;
            }
        }

        let mut seen_cues = BTreeSet::new();
        for cue in &self.cue_buses {
            if !seen_cues.insert(cue.id) {
                return Err(MonitorError::DuplicateCueBus { id: cue.id });
            }
            validate_gain_db("返听总线微调", cue.trim_db, MIN_TRIM_DB, MAX_TRIM_DB)?;
            validate_dim_db(cue.dim_on_talkback_db)?;
            validate_gain_db(
                "返听对讲注入",
                cue.talkback_inject_db,
                MIN_TALKBACK_GAIN_DB,
                MAX_TALKBACK_GAIN_DB,
            )?;
        }

        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MonitorCommand {
    SelectMonitorBus { bus_id: u32 },
    ToggleMonitorBus { bus_id: u32 },
    SetDim { enabled: bool },
    ToggleDim,
    SetMasterMute { muted: bool },
    ToggleMasterMute,
    SetBusMute { bus_id: u32, muted: bool },
    SetCueMute { cue_id: u32, muted: bool },
    SetMonoMode { mode: MonoFoldMode },
    CycleMonoMode,
    SetTalkbackMode { mode: TalkbackMode },
    SetTalkbackTargets { targets: Vec<TalkbackTarget> },
    SetTalkbackPressed { pressed: bool },
    UpdateTransport { activity: TransportActivity },
    SetMasterLevelDb { level_db: f64 },
    SetCueLevelDb { cue_id: u32, level_db: f64 },
    EmergencyMuteAll,
    ClearAllOverrides,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelGainMatrix {
    pub left_to_left: f64,
    pub right_to_left: f64,
    pub left_to_right: f64,
    pub right_to_right: f64,
    pub talkback_linear: f64,
    pub dimmed: bool,
    pub muted: bool,
    pub mono_mode: MonoFoldMode,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorBusOutputState {
    pub bus_id: u32,
    pub selected: bool,
    pub muted: bool,
    pub dimmed: bool,
    pub effective_gain_db: f64,
    pub effective_linear: f64,
    pub matrix: ChannelGainMatrix,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CueBusOutputState {
    pub cue_id: u32,
    pub muted: bool,
    pub dimmed_by_talkback: bool,
    pub receiving_talkback: bool,
    pub effective_gain_db: f64,
    pub effective_linear: f64,
    pub talkback_linear: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitorMatrixSnapshot {
    pub active_monitor_ids: Vec<u32>,
    pub dim_active: bool,
    pub master_mute: bool,
    pub mono_mode: MonoFoldMode,
    pub talkback_mode: TalkbackMode,
    pub talkback_active: bool,
    pub transport: TransportActivity,
    pub master_level_db: f64,
    pub monitor_outputs: Vec<MonitorBusOutputState>,
    pub cue_outputs: Vec<CueBusOutputState>,
    pub transition_count: u64,
}

#[derive(Clone, Debug, PartialEq)]
struct MonitorBusRuntime {
    config: MonitorBusConfig,
    selected: bool,
    muted: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct CueBusRuntime {
    config: CueBusConfig,
    muted: bool,
    level_db: f64,
}

#[derive(Clone, Debug)]
pub struct MonitorMatrixStateMachine {
    config: MonitorMatrixConfig,
    monitors: Vec<MonitorBusRuntime>,
    cues: Vec<CueBusRuntime>,
    dim_manual: bool,
    master_mute: bool,
    mono_mode: MonoFoldMode,
    talkback_mode: TalkbackMode,
    talkback_pressed: bool,
    talkback_targets: BTreeSet<TalkbackTarget>,
    transport: TransportActivity,
    master_level_db: f64,
    transition_count: u64,
}

impl MonitorMatrixStateMachine {
    pub fn new(config: MonitorMatrixConfig) -> Result<Self, MonitorError> {
        config.validate()?;
        let monitors = config
            .monitor_buses
            .iter()
            .enumerate()
            .map(|(index, bus)| MonitorBusRuntime {
                config: bus.clone(),
                selected: index == 0,
                muted: false,
            })
            .collect();
        let cues = config
            .cue_buses
            .iter()
            .map(|cue| CueBusRuntime {
                config: cue.clone(),
                muted: false,
                level_db: 0.0,
            })
            .collect();
        let mut talkback_targets = BTreeSet::new();
        if !config.cue_buses.is_empty() {
            talkback_targets.insert(TalkbackTarget::AllCues);
        }
        Ok(Self {
            config,
            monitors,
            cues,
            dim_manual: false,
            master_mute: false,
            mono_mode: MonoFoldMode::Stereo,
            talkback_mode: TalkbackMode::Off,
            talkback_pressed: false,
            talkback_targets,
            transport: TransportActivity::Stopped,
            master_level_db: 0.0,
            transition_count: 0,
        })
    }

    pub fn config(&self) -> &MonitorMatrixConfig {
        &self.config
    }

    pub fn is_talkback_active(&self) -> bool {
        match self.talkback_mode {
            TalkbackMode::Off => false,
            TalkbackMode::Momentary => self.talkback_pressed,
            TalkbackMode::Latched => true,
            TalkbackMode::AutoOnStop => {
                self.config.auto_talkback_on_stop
                    && (self.transport == TransportActivity::Stopped || self.talkback_pressed)
            }
        }
    }

    pub fn is_dim_active(&self) -> bool {
        self.dim_manual || self.is_talkback_active()
    }

    pub fn is_master_muted(&self) -> bool {
        self.master_mute
    }

    pub fn mono_mode(&self) -> MonoFoldMode {
        self.mono_mode
    }

    pub fn active_monitor_ids(&self) -> Vec<u32> {
        self.monitors
            .iter()
            .filter(|bus| bus.selected)
            .map(|bus| bus.config.id)
            .collect()
    }

    pub fn reset(&mut self) {
        for (index, bus) in self.monitors.iter_mut().enumerate() {
            bus.selected = index == 0;
            bus.muted = false;
        }
        for cue in &mut self.cues {
            cue.muted = false;
            cue.level_db = 0.0;
        }
        self.dim_manual = false;
        self.master_mute = false;
        self.mono_mode = MonoFoldMode::Stereo;
        self.talkback_mode = TalkbackMode::Off;
        self.talkback_pressed = false;
        self.talkback_targets.clear();
        if !self.cues.is_empty() {
            self.talkback_targets.insert(TalkbackTarget::AllCues);
        }
        self.transport = TransportActivity::Stopped;
        self.master_level_db = 0.0;
        self.transition_count = 0;
    }

    pub fn apply(
        &mut self,
        command: MonitorCommand,
    ) -> Result<MonitorMatrixSnapshot, MonitorError> {
        match command {
            MonitorCommand::SelectMonitorBus { bus_id } => {
                self.ensure_monitor_exists(bus_id)?;
                if self.config.exclusive_monitor_select {
                    for bus in &mut self.monitors {
                        bus.selected = bus.config.id == bus_id;
                    }
                } else if let Some(bus) = self
                    .monitors
                    .iter_mut()
                    .find(|item| item.config.id == bus_id)
                {
                    bus.selected = true;
                }
            }
            MonitorCommand::ToggleMonitorBus { bus_id } => {
                self.ensure_monitor_exists(bus_id)?;
                if let Some(bus) = self
                    .monitors
                    .iter_mut()
                    .find(|item| item.config.id == bus_id)
                {
                    bus.selected = !bus.selected;
                }
                if !self.monitors.iter().any(|bus| bus.selected) {
                    if let Some(bus) = self
                        .monitors
                        .iter_mut()
                        .find(|item| item.config.id == bus_id)
                    {
                        bus.selected = true;
                    }
                    return Err(MonitorError::NoActiveMonitorBus);
                }
            }
            MonitorCommand::SetDim { enabled } => {
                self.dim_manual = enabled;
            }
            MonitorCommand::ToggleDim => {
                self.dim_manual = !self.dim_manual;
            }
            MonitorCommand::SetMasterMute { muted } => {
                self.master_mute = muted;
            }
            MonitorCommand::ToggleMasterMute => {
                self.master_mute = !self.master_mute;
            }
            MonitorCommand::SetBusMute { bus_id, muted } => {
                let bus = self
                    .monitors
                    .iter_mut()
                    .find(|item| item.config.id == bus_id)
                    .ok_or(MonitorError::UnknownMonitorBus { id: bus_id })?;
                bus.muted = muted;
            }
            MonitorCommand::SetCueMute { cue_id, muted } => {
                let cue = self
                    .cues
                    .iter_mut()
                    .find(|item| item.config.id == cue_id)
                    .ok_or(MonitorError::UnknownCueBus { id: cue_id })?;
                cue.muted = muted;
            }
            MonitorCommand::SetMonoMode { mode } => {
                self.mono_mode = mode;
            }
            MonitorCommand::CycleMonoMode => {
                self.mono_mode = self.mono_mode.next_mode();
            }
            MonitorCommand::SetTalkbackMode { mode } => {
                if mode != TalkbackMode::Off && self.talkback_targets.is_empty() {
                    return Err(MonitorError::InvalidTalkbackTarget);
                }
                self.talkback_mode = mode;
                if mode == TalkbackMode::Off {
                    self.talkback_pressed = false;
                }
            }
            MonitorCommand::SetTalkbackTargets { targets } => {
                let mut next_targets = BTreeSet::new();
                for target in targets {
                    match target {
                        TalkbackTarget::AllCues => {
                            next_targets.insert(target);
                        }
                        TalkbackTarget::CueBus(id) => {
                            self.ensure_cue_exists(id)?;
                            next_targets.insert(target);
                        }
                        TalkbackTarget::MonitorBus(id) => {
                            self.ensure_monitor_exists(id)?;
                            next_targets.insert(target);
                        }
                    }
                }
                if self.talkback_mode != TalkbackMode::Off && next_targets.is_empty() {
                    return Err(MonitorError::InvalidTalkbackTarget);
                }
                self.talkback_targets = next_targets;
            }
            MonitorCommand::SetTalkbackPressed { pressed } => {
                self.talkback_pressed = pressed;
            }
            MonitorCommand::UpdateTransport { activity } => {
                self.transport = activity;
            }
            MonitorCommand::SetMasterLevelDb { level_db } => {
                validate_gain_db("主监听电平", level_db, MIN_LEVEL_DB, MAX_LEVEL_DB)?;
                self.master_level_db = level_db;
            }
            MonitorCommand::SetCueLevelDb { cue_id, level_db } => {
                validate_gain_db("返听电平", level_db, MIN_LEVEL_DB, MAX_LEVEL_DB)?;
                let cue = self
                    .cues
                    .iter_mut()
                    .find(|item| item.config.id == cue_id)
                    .ok_or(MonitorError::UnknownCueBus { id: cue_id })?;
                cue.level_db = level_db;
            }
            MonitorCommand::EmergencyMuteAll => {
                self.master_mute = true;
                self.talkback_mode = TalkbackMode::Off;
                self.talkback_pressed = false;
                for bus in &mut self.monitors {
                    bus.muted = true;
                }
                for cue in &mut self.cues {
                    cue.muted = true;
                }
            }
            MonitorCommand::ClearAllOverrides => {
                self.dim_manual = false;
                self.master_mute = false;
                self.mono_mode = MonoFoldMode::Stereo;
                self.talkback_mode = TalkbackMode::Off;
                self.talkback_pressed = false;
                for bus in &mut self.monitors {
                    bus.muted = false;
                }
                for cue in &mut self.cues {
                    cue.muted = false;
                }
            }
        }
        self.transition_count = self.transition_count.saturating_add(1);
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> MonitorMatrixSnapshot {
        let talkback_active = self.is_talkback_active();
        let dim_active = self.is_dim_active();

        let monitor_outputs = self
            .monitors
            .iter()
            .map(|bus| {
                let talkback_hits_bus = talkback_active
                    && self
                        .talkback_targets
                        .contains(&TalkbackTarget::MonitorBus(bus.config.id));
                let dimmed = self.dim_manual || (talkback_active && bus.config.allow_talkback_dim);
                let muted = self.master_mute || bus.muted || !bus.selected;
                let dim_db = if dimmed {
                    let manual_dim = bus
                        .config
                        .dim_override_db
                        .unwrap_or(self.config.default_dim_db);
                    if talkback_active && bus.config.allow_talkback_dim && !self.dim_manual {
                        self.config.talkback_auto_dim_db
                    } else if talkback_active && bus.config.allow_talkback_dim {
                        manual_dim.min(self.config.talkback_auto_dim_db)
                    } else {
                        manual_dim
                    }
                } else {
                    0.0
                };
                let effective_gain_db = if muted {
                    SILENCE_FLOOR_DB
                } else {
                    self.master_level_db + bus.config.trim_db + dim_db
                };
                let effective_linear = if muted {
                    0.0
                } else {
                    db_to_linear(effective_gain_db)
                };
                let applied_mono = if bus.config.allow_mono {
                    self.mono_mode
                } else {
                    MonoFoldMode::Stereo
                };
                let (ll, rl, lr, rr) = mono_fold_matrix(applied_mono);
                let talkback_linear = if talkback_hits_bus && !muted {
                    db_to_linear(self.config.talkback_mic_gain_db)
                } else {
                    0.0
                };
                MonitorBusOutputState {
                    bus_id: bus.config.id,
                    selected: bus.selected,
                    muted,
                    dimmed,
                    effective_gain_db,
                    effective_linear,
                    matrix: ChannelGainMatrix {
                        left_to_left: ll * effective_linear,
                        right_to_left: rl * effective_linear,
                        left_to_right: lr * effective_linear,
                        right_to_right: rr * effective_linear,
                        talkback_linear,
                        dimmed,
                        muted,
                        mono_mode: applied_mono,
                    },
                }
            })
            .collect();

        let cue_outputs = self
            .cues
            .iter()
            .map(|cue| {
                let receiving_talkback = talkback_active
                    && (self.talkback_targets.contains(&TalkbackTarget::AllCues)
                        || self
                            .talkback_targets
                            .contains(&TalkbackTarget::CueBus(cue.config.id)));
                let muted = cue.muted || (self.master_mute && !cue.config.mute_independent);
                let dimmed_by_talkback = receiving_talkback && !muted;
                let dim_db = if dimmed_by_talkback {
                    cue.config.dim_on_talkback_db
                } else {
                    0.0
                };
                let effective_gain_db = if muted {
                    SILENCE_FLOOR_DB
                } else {
                    cue.level_db + cue.config.trim_db + dim_db
                };
                let effective_linear = if muted {
                    0.0
                } else {
                    db_to_linear(effective_gain_db)
                };
                let talkback_linear = if receiving_talkback && !muted {
                    db_to_linear(self.config.talkback_mic_gain_db + cue.config.talkback_inject_db)
                } else {
                    0.0
                };
                CueBusOutputState {
                    cue_id: cue.config.id,
                    muted,
                    dimmed_by_talkback,
                    receiving_talkback,
                    effective_gain_db,
                    effective_linear,
                    talkback_linear,
                }
            })
            .collect();

        MonitorMatrixSnapshot {
            active_monitor_ids: self.active_monitor_ids(),
            dim_active,
            master_mute: self.master_mute,
            mono_mode: self.mono_mode,
            talkback_mode: self.talkback_mode,
            talkback_active,
            transport: self.transport,
            master_level_db: self.master_level_db,
            monitor_outputs,
            cue_outputs,
            transition_count: self.transition_count,
        }
    }

    pub fn evaluate_monitor_frame(
        &self,
        bus_id: u32,
        left: f64,
        right: f64,
        talkback_sample: f64,
    ) -> Result<(f64, f64), MonitorError> {
        let snapshot = self.snapshot();
        let output = snapshot
            .monitor_outputs
            .iter()
            .find(|item| item.bus_id == bus_id)
            .ok_or(MonitorError::UnknownMonitorBus { id: bus_id })?;
        let out_l = output.matrix.left_to_left * left
            + output.matrix.right_to_left * right
            + output.matrix.talkback_linear * talkback_sample;
        let out_r = output.matrix.left_to_right * left
            + output.matrix.right_to_right * right
            + output.matrix.talkback_linear * talkback_sample;
        Ok((out_l, out_r))
    }

    pub fn evaluate_cue_frame(
        &self,
        cue_id: u32,
        left: f64,
        right: f64,
        talkback_sample: f64,
    ) -> Result<(f64, f64), MonitorError> {
        let snapshot = self.snapshot();
        let output = snapshot
            .cue_outputs
            .iter()
            .find(|item| item.cue_id == cue_id)
            .ok_or(MonitorError::UnknownCueBus { id: cue_id })?;
        let inject = output.talkback_linear * talkback_sample;
        Ok((
            output.effective_linear * left + inject,
            output.effective_linear * right + inject,
        ))
    }

    fn ensure_monitor_exists(&self, bus_id: u32) -> Result<(), MonitorError> {
        if self.monitors.iter().any(|bus| bus.config.id == bus_id) {
            Ok(())
        } else {
            Err(MonitorError::UnknownMonitorBus { id: bus_id })
        }
    }

    fn ensure_cue_exists(&self, cue_id: u32) -> Result<(), MonitorError> {
        if self.cues.iter().any(|cue| cue.config.id == cue_id) {
            Ok(())
        } else {
            Err(MonitorError::UnknownCueBus { id: cue_id })
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn mono_fold_matrix(mode: MonoFoldMode) -> (f64, f64, f64, f64) {
    match mode {
        MonoFoldMode::Stereo => (1.0, 0.0, 0.0, 1.0),
        MonoFoldMode::MonoSum => (0.5, 0.5, 0.5, 0.5),
        MonoFoldMode::LeftOnly => (1.0, 0.0, 1.0, 0.0),
        MonoFoldMode::RightOnly => (0.0, 1.0, 0.0, 1.0),
        MonoFoldMode::MidOnly => (0.5, 0.5, 0.5, 0.5),
        MonoFoldMode::SideOnly => (0.5, -0.5, -0.5, 0.5),
        MonoFoldMode::PolarityInvertRight => (1.0, 0.0, 0.0, -1.0),
    }
}

fn validate_dim_db(value: f64) -> Result<(), MonitorError> {
    if !value.is_finite() || !(MIN_DIM_DB..=MAX_DIM_DB).contains(&value) {
        Err(MonitorError::InvalidDimAttenuationDb { value })
    } else {
        Ok(())
    }
}

fn validate_gain_db(
    label: &'static str,
    value: f64,
    min_db: f64,
    max_db: f64,
) -> Result<(), MonitorError> {
    if !value.is_finite() || !(min_db..=max_db).contains(&value) {
        Err(MonitorError::InvalidGainDb { label, value })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests;
