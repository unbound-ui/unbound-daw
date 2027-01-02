use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CHANNEL_ID: u16 = 256;
const MIN_NOMINAL_PHANTOM_MV: u32 = 44_000;
const MAX_NOMINAL_PHANTOM_MV: u32 = 52_000;
const DEFAULT_MAX_CURRENT_MA_TENTHS: u16 = 140;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(u16);

impl ChannelId {
    pub fn new(raw: u16) -> Result<Self, InterlockError> {
        if raw == 0 || raw > MAX_CHANNEL_ID {
            return Err(InterlockError::InvalidChannelId(raw));
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputMode {
    Mic,
    Line,
    HiZ,
    RibbonPassive,
    RibbonActive,
}

impl InputMode {
    pub fn allows_phantom(self) -> bool {
        matches!(self, Self::Mic | Self::RibbonActive)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mic => "话筒",
            Self::Line => "线路",
            Self::HiZ => "高阻乐器",
            Self::RibbonPassive => "无源铝带",
            Self::RibbonActive => "有源铝带",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Mic => 1,
            Self::Line => 2,
            Self::HiZ => 3,
            Self::RibbonPassive => 4,
            Self::RibbonActive => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhantomState {
    Off,
    RampMutePending,
    Charging,
    On,
    Discharging,
    FaultLocked,
}

impl PhantomState {
    pub fn is_active_or_transitioning(self) -> bool {
        matches!(
            self,
            Self::RampMutePending | Self::Charging | Self::On | Self::Discharging
        )
    }

    pub fn is_transitioning(self) -> bool {
        matches!(
            self,
            Self::RampMutePending | Self::Charging | Self::Discharging
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "已关闭",
            Self::RampMutePending => "静音等待",
            Self::Charging => "升压充电中",
            Self::On => "已开启",
            Self::Discharging => "泄放关断中",
            Self::FaultLocked => "故障锁定",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::RampMutePending => 1,
            Self::Charging => 2,
            Self::On => 3,
            Self::Discharging => 4,
            Self::FaultLocked => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PadState {
    Bypassed,
    Attenuated20Db,
    Attenuated30Db,
}

impl PadState {
    pub fn attenuation_db_tenths(self) -> i16 {
        match self {
            Self::Bypassed => 0,
            Self::Attenuated20Db => 200,
            Self::Attenuated30Db => 300,
        }
    }

    pub fn next_step_up(self) -> Option<Self> {
        match self {
            Self::Bypassed => Some(Self::Attenuated20Db),
            Self::Attenuated20Db => Some(Self::Attenuated30Db),
            Self::Attenuated30Db => None,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Bypassed => 0,
            Self::Attenuated20Db => 1,
            Self::Attenuated30Db => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreampGainRange {
    pub min_db_tenths: i16,
    pub max_db_tenths: i16,
    pub step_db_tenths: i16,
}

impl PreampGainRange {
    pub fn validate(&self) -> Result<(), InterlockError> {
        if self.step_db_tenths <= 0 {
            return Err(InterlockError::InvalidConfig(
                "增益步进必须大于零".to_string(),
            ));
        }
        if self.min_db_tenths >= self.max_db_tenths {
            return Err(InterlockError::InvalidConfig(
                "最小增益必须小于最大增益".to_string(),
            ));
        }
        if (self.max_db_tenths - self.min_db_tenths) % self.step_db_tenths != 0 {
            return Err(InterlockError::InvalidConfig(
                "增益范围必须是步进的整数倍".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FaultKind {
    OverCurrent,
    UnderVoltage,
    OverVoltage,
    CableDisconnectHot,
    RibbonProtectionTrip,
}

impl FaultKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OverCurrent => "幻象电源过流",
            Self::UnderVoltage => "幻象电源欠压",
            Self::OverVoltage => "幻象电源过压",
            Self::CableDisconnectHot => "带电热插拔断线",
            Self::RibbonProtectionTrip => "铝带话筒保护触发",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::OverCurrent => 1,
            Self::UnderVoltage => 2,
            Self::OverVoltage => 3,
            Self::CableDisconnectHot => 4,
            Self::RibbonProtectionTrip => 5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InterlockError {
    InvalidChannelId(u16),
    ChannelAlreadyExists(u16),
    ChannelNotFound(u16),
    InvalidConfig(String),
    GainOutOfRange {
        channel: u16,
        requested: i16,
        min: i16,
        max: i16,
    },
    GainStepMismatch {
        channel: u16,
        requested: i16,
        step: i16,
    },
    PhantomBlockedByMode {
        channel: u16,
        mode: InputMode,
    },
    PhantomBlockedByCable {
        channel: u16,
    },
    PhantomBlockedByGain {
        channel: u16,
        current: i16,
        limit: i16,
    },
    PhantomBlockedByMute {
        channel: u16,
    },
    PhantomTransitionActive {
        channel: u16,
        state: PhantomState,
    },
    PhantomFaultLocked {
        channel: u16,
        reason: FaultKind,
    },
    ModeSwitchWhilePhantomActive {
        channel: u16,
        state: PhantomState,
    },
    PadSwitchRequiresMute {
        channel: u16,
    },
    UnmuteBlockedDuringTransition {
        channel: u16,
        state: PhantomState,
    },
    LinkGroupMismatch {
        group_id: u16,
        detail: String,
    },
    TelemetryOutOfRange {
        channel: u16,
        detail: String,
    },
    NoFaultToClear {
        channel: u16,
    },
}

impl fmt::Display for InterlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(raw) => {
                write!(f, "无效通道编号 {raw}，合法范围为 1 至 {MAX_CHANNEL_ID}")
            }
            Self::ChannelAlreadyExists(ch) => write!(f, "通道 {ch} 已注册，禁止重复注册"),
            Self::ChannelNotFound(ch) => write!(f, "未找到通道 {ch}"),
            Self::InvalidConfig(msg) => write!(f, "互锁配置无效：{msg}"),
            Self::GainOutOfRange {
                channel,
                requested,
                min,
                max,
            } => write!(
                f,
                "通道 {channel} 增益 {requested} 超出允许范围 [{min}, {max}]"
            ),
            Self::GainStepMismatch {
                channel,
                requested,
                step,
            } => write!(f, "通道 {channel} 增益 {requested} 不符合步进 {step}"),
            Self::PhantomBlockedByMode { channel, mode } => write!(
                f,
                "通道 {channel} 当前输入模式为{}，禁止开启 48V 幻象电源",
                mode.label_zh()
            ),
            Self::PhantomBlockedByCable { channel } => {
                write!(
                    f,
                    "通道 {channel} 未检测到有效线缆连接，禁止开启 48V 幻象电源"
                )
            }
            Self::PhantomBlockedByGain {
                channel,
                current,
                limit,
            } => write!(
                f,
                "通道 {channel} 当前增益 {current} 高于安全切换上限 {limit}"
            ),
            Self::PhantomBlockedByMute { channel } => {
                write!(f, "通道 {channel} 未处于静音状态，禁止切换 48V 幻象电源")
            }
            Self::PhantomTransitionActive { channel, state } => write!(
                f,
                "通道 {channel} 正处于{}阶段，无法重复触发切换",
                state.label_zh()
            ),
            Self::PhantomFaultLocked { channel, reason } => write!(
                f,
                "通道 {channel} 因{}处于故障锁定状态，请先排查并清除故障",
                reason.label_zh()
            ),
            Self::ModeSwitchWhilePhantomActive { channel, state } => write!(
                f,
                "通道 {channel} 幻象电源状态为{}，必须完全关断后才允许切换输入模式",
                state.label_zh()
            ),
            Self::PadSwitchRequiresMute { channel } => {
                write!(
                    f,
                    "通道 {channel} 在 48V 启用或过渡期间切换衰减器必须先静音"
                )
            }
            Self::UnmuteBlockedDuringTransition { channel, state } => write!(
                f,
                "通道 {channel} 处于{}阶段，禁止解除静音",
                state.label_zh()
            ),
            Self::LinkGroupMismatch { group_id, detail } => {
                write!(f, "联动组 {group_id} 互锁校验失败：{detail}")
            }
            Self::TelemetryOutOfRange { channel, detail } => {
                write!(f, "通道 {channel} 遥测数据异常：{detail}")
            }
            Self::NoFaultToClear { channel } => {
                write!(f, "通道 {channel} 当前没有可清除的故障锁定")
            }
        }
    }
}

impl Error for InterlockError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelInterlockConfig {
    pub channel_id: ChannelId,
    pub input_mode: InputMode,
    pub gain_range: PreampGainRange,
    pub default_pad: PadState,
    pub mute_settle_ms: u32,
    pub charge_ramp_ms: u32,
    pub discharge_ramp_ms: u32,
    pub max_safe_gain_during_toggle_db_tenths: i16,
    pub max_effective_input_db_tenths: i16,
    pub overcurrent_limit_ma_tenths: u16,
    pub undervoltage_min_mv: u32,
    pub overvoltage_max_mv: u32,
    pub cable_presence_required: bool,
    pub auto_pad_on_clip: bool,
    pub link_group_id: Option<u16>,
}

impl ChannelInterlockConfig {
    pub fn validate(&self) -> Result<(), InterlockError> {
        self.gain_range.validate()?;
        if self.mute_settle_ms == 0 {
            return Err(InterlockError::InvalidConfig(
                "静音稳定时间必须大于零毫秒".to_string(),
            ));
        }
        if self.charge_ramp_ms == 0 || self.discharge_ramp_ms == 0 {
            return Err(InterlockError::InvalidConfig(
                "升压与泄放斜坡时间必须大于零毫秒".to_string(),
            ));
        }
        if self.max_safe_gain_during_toggle_db_tenths < self.gain_range.min_db_tenths
            || self.max_safe_gain_during_toggle_db_tenths > self.gain_range.max_db_tenths
        {
            return Err(InterlockError::InvalidConfig(
                "安全切换增益上限必须落在话放增益范围内".to_string(),
            ));
        }
        if self.overcurrent_limit_ma_tenths == 0
            || self.overcurrent_limit_ma_tenths > DEFAULT_MAX_CURRENT_MA_TENTHS
        {
            return Err(InterlockError::InvalidConfig(
                "过流保护阈值必须在 1 至 140（0.1mA 单位）之间".to_string(),
            ));
        }
        if self.undervoltage_min_mv < MIN_NOMINAL_PHANTOM_MV
            || self.overvoltage_max_mv > MAX_NOMINAL_PHANTOM_MV
            || self.undervoltage_min_mv >= self.overvoltage_max_mv
        {
            return Err(InterlockError::InvalidConfig(
                "幻象电压窗口必须在 44000mV 至 52000mV 且下限小于上限".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRuntimeState {
    pub phantom_state: PhantomState,
    pub pad_state: PadState,
    pub gain_db_tenths: i16,
    pub preamp_muted: bool,
    pub cable_connected: bool,
    pub measured_voltage_mv: u32,
    pub measured_current_ma_tenths: u16,
    pub peak_input_db_tenths: i16,
    pub elapsed_stage_ms: u32,
    pub saved_gain_before_toggle_db_tenths: Option<i16>,
    pub interlock_locked: bool,
    pub fault_reason: Option<FaultKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterlockEventKind {
    ChannelRegistered,
    PhantomEnableRequested,
    PhantomDisableRequested,
    PhantomStageAdvanced,
    PhantomFaultTriggered,
    PhantomFaultCleared,
    GainAdjusted,
    PadChanged,
    MuteChanged,
    ModeChanged,
    CableStateChanged,
    AutoPadEngaged,
    LinkGroupBound,
    LinkGroupUnbound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterlockEvent {
    pub seq: u64,
    pub channel: ChannelId,
    pub timestamp_ms: u64,
    pub kind: InterlockEventKind,
    pub detail: String,
}

#[derive(Clone, Debug)]
struct ChannelEntry {
    config: ChannelInterlockConfig,
    state: ChannelRuntimeState,
}

#[derive(Clone, Debug)]
pub struct InterlockController {
    channels: BTreeMap<ChannelId, ChannelEntry>,
    link_groups: BTreeMap<u16, BTreeSet<ChannelId>>,
    events: Vec<InterlockEvent>,
    next_seq: u64,
    max_events: usize,
}

impl InterlockController {
    pub fn new(max_events: usize) -> Result<Self, InterlockError> {
        if max_events == 0 {
            return Err(InterlockError::InvalidConfig(
                "事件审计队列容量必须大于零".to_string(),
            ));
        }
        Ok(Self {
            channels: BTreeMap::new(),
            link_groups: BTreeMap::new(),
            events: Vec::new(),
            next_seq: 1,
            max_events,
        })
    }

    pub fn register_channel(
        &mut self,
        config: ChannelInterlockConfig,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        config.validate()?;
        let channel_id = config.channel_id;
        if self.channels.contains_key(&channel_id) {
            return Err(InterlockError::ChannelAlreadyExists(channel_id.get()));
        }
        let initial_state = ChannelRuntimeState {
            phantom_state: PhantomState::Off,
            pad_state: config.default_pad,
            gain_db_tenths: config.gain_range.min_db_tenths,
            preamp_muted: true,
            cable_connected: false,
            measured_voltage_mv: 0,
            measured_current_ma_tenths: 0,
            peak_input_db_tenths: -960,
            elapsed_stage_ms: 0,
            saved_gain_before_toggle_db_tenths: None,
            interlock_locked: false,
            fault_reason: None,
        };
        let group_id = config.link_group_id;
        self.channels.insert(
            channel_id,
            ChannelEntry {
                config,
                state: initial_state,
            },
        );
        if let Some(gid) = group_id {
            self.link_groups.entry(gid).or_default().insert(channel_id);
        }
        self.push_event(
            channel_id,
            timestamp_ms,
            InterlockEventKind::ChannelRegistered,
            "通道已注册并进入默认安全静音状态".to_string(),
        );
        Ok(())
    }

    pub fn set_cable_connected(
        &mut self,
        channel: ChannelId,
        connected: bool,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        let was_connected = entry.state.cable_connected;
        entry.state.cable_connected = connected;
        let trip_hot_disconnect =
            was_connected && !connected && entry.state.phantom_state.is_active_or_transitioning();
        if trip_hot_disconnect {
            entry.state.phantom_state = PhantomState::FaultLocked;
            entry.state.preamp_muted = true;
            entry.state.interlock_locked = true;
            entry.state.fault_reason = Some(FaultKind::CableDisconnectHot);
            entry.state.elapsed_stage_ms = 0;
            self.push_event(
                channel,
                timestamp_ms,
                InterlockEventKind::PhantomFaultTriggered,
                "检测到带电热插拔断线，已强制锁定并静音".to_string(),
            );
            return Err(InterlockError::PhantomFaultLocked {
                channel: channel.get(),
                reason: FaultKind::CableDisconnectHot,
            });
        }
        let detail = if connected {
            "线缆已接入".to_string()
        } else {
            "线缆已断开".to_string()
        };
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::CableStateChanged,
            detail,
        );
        Ok(())
    }

    pub fn set_input_mode(
        &mut self,
        channel: ChannelId,
        mode: InputMode,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if entry.state.phantom_state != PhantomState::Off {
            return Err(InterlockError::ModeSwitchWhilePhantomActive {
                channel: channel.get(),
                state: entry.state.phantom_state,
            });
        }
        entry.config.input_mode = mode;
        entry.state.preamp_muted = true;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::ModeChanged,
            format!("输入模式切换为{}并保持静音", mode.label_zh()),
        );
        Ok(())
    }

    pub fn set_mute(
        &mut self,
        channel: ChannelId,
        muted: bool,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if !muted && entry.state.phantom_state.is_transitioning() {
            return Err(InterlockError::UnmuteBlockedDuringTransition {
                channel: channel.get(),
                state: entry.state.phantom_state,
            });
        }
        if !muted && entry.state.phantom_state == PhantomState::FaultLocked {
            let reason = entry
                .state
                .fault_reason
                .unwrap_or(FaultKind::RibbonProtectionTrip);
            return Err(InterlockError::PhantomFaultLocked {
                channel: channel.get(),
                reason,
            });
        }
        entry.state.preamp_muted = muted;
        let detail = if muted {
            "话放已静音".to_string()
        } else {
            "话放已解除静音".to_string()
        };
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::MuteChanged,
            detail,
        );
        Ok(())
    }

    pub fn set_gain_db_tenths(
        &mut self,
        channel: ChannelId,
        gain_db_tenths: i16,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        let range = entry.config.gain_range;
        if gain_db_tenths < range.min_db_tenths || gain_db_tenths > range.max_db_tenths {
            return Err(InterlockError::GainOutOfRange {
                channel: channel.get(),
                requested: gain_db_tenths,
                min: range.min_db_tenths,
                max: range.max_db_tenths,
            });
        }
        if (gain_db_tenths - range.min_db_tenths) % range.step_db_tenths != 0 {
            return Err(InterlockError::GainStepMismatch {
                channel: channel.get(),
                requested: gain_db_tenths,
                step: range.step_db_tenths,
            });
        }
        if entry.state.phantom_state.is_transitioning()
            && gain_db_tenths > entry.config.max_safe_gain_during_toggle_db_tenths
        {
            return Err(InterlockError::PhantomBlockedByGain {
                channel: channel.get(),
                current: gain_db_tenths,
                limit: entry.config.max_safe_gain_during_toggle_db_tenths,
            });
        }
        entry.state.gain_db_tenths = gain_db_tenths;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::GainAdjusted,
            format!("话放增益调整为 {gain_db_tenths}（0.1dB）"),
        );
        Ok(())
    }

    pub fn set_pad(
        &mut self,
        channel: ChannelId,
        pad: PadState,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if entry.state.phantom_state.is_active_or_transitioning() && !entry.state.preamp_muted {
            return Err(InterlockError::PadSwitchRequiresMute {
                channel: channel.get(),
            });
        }
        entry.state.pad_state = pad;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::PadChanged,
            format!("衰减器切换为 {}（0.1dB）", pad.attenuation_db_tenths()),
        );
        Ok(())
    }

    pub fn request_phantom_enable(
        &mut self,
        channel: ChannelId,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        self.validate_phantom_enable(channel)?;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if entry.state.gain_db_tenths > entry.config.max_safe_gain_during_toggle_db_tenths {
            entry.state.saved_gain_before_toggle_db_tenths = Some(entry.state.gain_db_tenths);
            entry.state.gain_db_tenths = entry.config.max_safe_gain_during_toggle_db_tenths;
        } else {
            entry.state.saved_gain_before_toggle_db_tenths = None;
        }
        entry.state.preamp_muted = true;
        entry.state.phantom_state = PhantomState::RampMutePending;
        entry.state.elapsed_stage_ms = 0;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::PhantomEnableRequested,
            "已发起 48V 开启请求，进入静音等待阶段".to_string(),
        );
        Ok(())
    }

    pub fn request_phantom_disable(
        &mut self,
        channel: ChannelId,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        self.validate_phantom_disable(channel)?;
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if entry.state.gain_db_tenths > entry.config.max_safe_gain_during_toggle_db_tenths {
            entry.state.saved_gain_before_toggle_db_tenths = Some(entry.state.gain_db_tenths);
            entry.state.gain_db_tenths = entry.config.max_safe_gain_during_toggle_db_tenths;
        }
        entry.state.preamp_muted = true;
        entry.state.phantom_state = PhantomState::Discharging;
        entry.state.elapsed_stage_ms = 0;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::PhantomDisableRequested,
            "已发起 48V 关断请求，进入泄放阶段".to_string(),
        );
        Ok(())
    }

    pub fn advance_stage(
        &mut self,
        channel: ChannelId,
        delta_ms: u32,
        timestamp_ms: u64,
    ) -> Result<PhantomState, InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        let next_state = match entry.state.phantom_state {
            PhantomState::RampMutePending => {
                entry.state.elapsed_stage_ms =
                    entry.state.elapsed_stage_ms.saturating_add(delta_ms);
                if entry.state.elapsed_stage_ms >= entry.config.mute_settle_ms {
                    entry.state.phantom_state = PhantomState::Charging;
                    entry.state.elapsed_stage_ms = 0;
                    Some(PhantomState::Charging)
                } else {
                    None
                }
            }
            PhantomState::Charging => {
                entry.state.elapsed_stage_ms =
                    entry.state.elapsed_stage_ms.saturating_add(delta_ms);
                if entry.state.elapsed_stage_ms >= entry.config.charge_ramp_ms {
                    entry.state.phantom_state = PhantomState::On;
                    entry.state.elapsed_stage_ms = 0;
                    if let Some(saved) = entry.state.saved_gain_before_toggle_db_tenths.take() {
                        entry.state.gain_db_tenths = saved;
                    }
                    Some(PhantomState::On)
                } else {
                    None
                }
            }
            PhantomState::Discharging => {
                entry.state.elapsed_stage_ms =
                    entry.state.elapsed_stage_ms.saturating_add(delta_ms);
                if entry.state.elapsed_stage_ms >= entry.config.discharge_ramp_ms {
                    entry.state.phantom_state = PhantomState::Off;
                    entry.state.measured_voltage_mv = 0;
                    entry.state.measured_current_ma_tenths = 0;
                    entry.state.elapsed_stage_ms = 0;
                    if let Some(saved) = entry.state.saved_gain_before_toggle_db_tenths.take() {
                        entry.state.gain_db_tenths = saved;
                    }
                    Some(PhantomState::Off)
                } else {
                    None
                }
            }
            other => return Ok(other),
        };
        if let Some(state) = next_state {
            self.push_event(
                channel,
                timestamp_ms,
                InterlockEventKind::PhantomStageAdvanced,
                format!("幻象电源阶段推进至{}", state.label_zh()),
            );
            return Ok(state);
        }
        let current = self
            .channels
            .get(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?
            .state
            .phantom_state;
        Ok(current)
    }

    pub fn ingest_telemetry(
        &mut self,
        channel: ChannelId,
        voltage_mv: u32,
        current_ma_tenths: u16,
        peak_input_db_tenths: i16,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        if voltage_mv > 60_000 {
            return Err(InterlockError::TelemetryOutOfRange {
                channel: channel.get(),
                detail: "电压采样值超过硬件量程 60000mV".to_string(),
            });
        }
        if peak_input_db_tenths < -1200 || peak_input_db_tenths > 400 {
            return Err(InterlockError::TelemetryOutOfRange {
                channel: channel.get(),
                detail: "峰值输入电平采样值超出合理范围".to_string(),
            });
        }
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        entry.state.measured_voltage_mv = voltage_mv;
        entry.state.measured_current_ma_tenths = current_ma_tenths;
        entry.state.peak_input_db_tenths = peak_input_db_tenths;

        let mut fault: Option<FaultKind> = None;
        if matches!(
            entry.state.phantom_state,
            PhantomState::On | PhantomState::Charging
        ) {
            if current_ma_tenths > entry.config.overcurrent_limit_ma_tenths {
                fault = Some(FaultKind::OverCurrent);
            } else if voltage_mv > entry.config.overvoltage_max_mv {
                fault = Some(FaultKind::OverVoltage);
            } else if entry.state.phantom_state == PhantomState::On
                && voltage_mv < entry.config.undervoltage_min_mv
            {
                fault = Some(FaultKind::UnderVoltage);
            }
        } else if entry.state.phantom_state == PhantomState::Off
            && entry.config.input_mode == InputMode::RibbonPassive
            && voltage_mv >= 1_000
        {
            fault = Some(FaultKind::RibbonProtectionTrip);
        }

        if let Some(reason) = fault {
            entry.state.phantom_state = PhantomState::FaultLocked;
            entry.state.preamp_muted = true;
            entry.state.interlock_locked = true;
            entry.state.fault_reason = Some(reason);
            entry.state.elapsed_stage_ms = 0;
            self.push_event(
                channel,
                timestamp_ms,
                InterlockEventKind::PhantomFaultTriggered,
                format!("遥测触发故障锁定：{}", reason.label_zh()),
            );
            return Err(InterlockError::PhantomFaultLocked {
                channel: channel.get(),
                reason,
            });
        }

        let effective_input = peak_input_db_tenths
            .saturating_add(entry.state.gain_db_tenths)
            .saturating_sub(entry.state.pad_state.attenuation_db_tenths());
        let mut engaged_pad: Option<PadState> = None;
        if entry.config.auto_pad_on_clip
            && effective_input > entry.config.max_effective_input_db_tenths
            && let Some(next_pad) = entry.state.pad_state.next_step_up()
        {
            entry.state.pad_state = next_pad;
            engaged_pad = Some(next_pad);
        }
        if let Some(next_pad) = engaged_pad {
            self.push_event(
                channel,
                timestamp_ms,
                InterlockEventKind::AutoPadEngaged,
                format!(
                    "检测到输入削波风险，已自动切入 {}（0.1dB）衰减",
                    next_pad.attenuation_db_tenths()
                ),
            );
        }
        Ok(())
    }

    pub fn clear_fault(
        &mut self,
        channel: ChannelId,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get_mut(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if entry.state.phantom_state != PhantomState::FaultLocked {
            return Err(InterlockError::NoFaultToClear {
                channel: channel.get(),
            });
        }
        if entry.config.cable_presence_required
            && entry.state.fault_reason == Some(FaultKind::CableDisconnectHot)
            && !entry.state.cable_connected
        {
            return Err(InterlockError::PhantomBlockedByCable {
                channel: channel.get(),
            });
        }
        entry.state.phantom_state = PhantomState::Off;
        entry.state.interlock_locked = false;
        entry.state.fault_reason = None;
        entry.state.preamp_muted = true;
        entry.state.measured_voltage_mv = 0;
        entry.state.measured_current_ma_tenths = 0;
        entry.state.elapsed_stage_ms = 0;
        self.push_event(
            channel,
            timestamp_ms,
            InterlockEventKind::PhantomFaultCleared,
            "故障已清除，通道复位至安全关断与静音状态".to_string(),
        );
        Ok(())
    }

    pub fn bind_link_group(
        &mut self,
        group_id: u16,
        channels: BTreeSet<ChannelId>,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        if channels.len() < 2 {
            return Err(InterlockError::LinkGroupMismatch {
                group_id,
                detail: "联动组至少需要两个通道".to_string(),
            });
        }
        let mut expected_mode: Option<InputMode> = None;
        for ch in &channels {
            let entry = self
                .channels
                .get(ch)
                .ok_or(InterlockError::ChannelNotFound(ch.get()))?;
            match expected_mode {
                None => expected_mode = Some(entry.config.input_mode),
                Some(m) if m != entry.config.input_mode => {
                    return Err(InterlockError::LinkGroupMismatch {
                        group_id,
                        detail: "组内通道输入模式不一致".to_string(),
                    });
                }
                Some(_) => {}
            }
        }
        if let Some(old_members) = self.link_groups.remove(&group_id) {
            for ch in old_members {
                if let Some(entry) = self.channels.get_mut(&ch) {
                    entry.config.link_group_id = None;
                }
                self.push_event(
                    ch,
                    timestamp_ms,
                    InterlockEventKind::LinkGroupUnbound,
                    format!("已从联动组 {group_id} 解绑"),
                );
            }
        }
        for ch in &channels {
            if let Some(entry) = self.channels.get_mut(ch) {
                entry.config.link_group_id = Some(group_id);
            }
            self.push_event(
                *ch,
                timestamp_ms,
                InterlockEventKind::LinkGroupBound,
                format!("已绑定至联动组 {group_id}"),
            );
        }
        self.link_groups.insert(group_id, channels);
        Ok(())
    }

    pub fn apply_group_phantom(
        &mut self,
        group_id: u16,
        enable: bool,
        timestamp_ms: u64,
    ) -> Result<(), InterlockError> {
        let members: Vec<ChannelId> = self
            .link_groups
            .get(&group_id)
            .ok_or_else(|| InterlockError::LinkGroupMismatch {
                group_id,
                detail: "联动组不存在".to_string(),
            })?
            .iter()
            .copied()
            .collect();
        for ch in &members {
            if enable {
                self.validate_phantom_enable(*ch)?;
            } else {
                self.validate_phantom_disable(*ch)?;
            }
        }
        for ch in members {
            if enable {
                self.request_phantom_enable(ch, timestamp_ms)?;
            } else {
                self.request_phantom_disable(ch, timestamp_ms)?;
            }
        }
        Ok(())
    }

    pub fn effective_gain_db_tenths(&self, channel: ChannelId) -> Result<i16, InterlockError> {
        let entry = self
            .channels
            .get(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        Ok(entry
            .state
            .gain_db_tenths
            .saturating_sub(entry.state.pad_state.attenuation_db_tenths()))
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (ch, entry) in &self.channels {
            hash = fnv_u16(hash, ch.get());
            hash = fnv_u8(hash, entry.config.input_mode.code());
            hash = fnv_u8(hash, entry.state.phantom_state.code());
            hash = fnv_u8(hash, entry.state.pad_state.code());
            hash = fnv_u16(hash, entry.state.gain_db_tenths as u16);
            hash = fnv_u8(hash, u8::from(entry.state.preamp_muted));
            hash = fnv_u8(hash, u8::from(entry.state.cable_connected));
            hash = fnv_u8(hash, u8::from(entry.state.interlock_locked));
            let fault_code = entry.state.fault_reason.map_or(0, FaultKind::code);
            hash = fnv_u8(hash, fault_code);
        }
        for (gid, members) in &self.link_groups {
            hash = fnv_u16(hash, *gid);
            for ch in members {
                hash = fnv_u16(hash, ch.get());
            }
        }
        hash
    }

    pub fn state(&self, channel: ChannelId) -> Result<&ChannelRuntimeState, InterlockError> {
        self.channels
            .get(&channel)
            .map(|entry| &entry.state)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))
    }

    pub fn config(&self, channel: ChannelId) -> Result<&ChannelInterlockConfig, InterlockError> {
        self.channels
            .get(&channel)
            .map(|entry| &entry.config)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))
    }

    pub fn events(&self) -> &[InterlockEvent] {
        &self.events
    }

    pub fn link_group(&self, group_id: u16) -> Option<&BTreeSet<ChannelId>> {
        self.link_groups.get(&group_id)
    }

    fn validate_phantom_enable(&self, channel: ChannelId) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if let Some(reason) = entry.state.fault_reason {
            return Err(InterlockError::PhantomFaultLocked {
                channel: channel.get(),
                reason,
            });
        }
        if entry.state.phantom_state != PhantomState::Off {
            return Err(InterlockError::PhantomTransitionActive {
                channel: channel.get(),
                state: entry.state.phantom_state,
            });
        }
        if !entry.config.input_mode.allows_phantom() {
            return Err(InterlockError::PhantomBlockedByMode {
                channel: channel.get(),
                mode: entry.config.input_mode,
            });
        }
        if entry.config.cable_presence_required && !entry.state.cable_connected {
            return Err(InterlockError::PhantomBlockedByCable {
                channel: channel.get(),
            });
        }
        Ok(())
    }

    fn validate_phantom_disable(&self, channel: ChannelId) -> Result<(), InterlockError> {
        let entry = self
            .channels
            .get(&channel)
            .ok_or(InterlockError::ChannelNotFound(channel.get()))?;
        if let Some(reason) = entry.state.fault_reason {
            return Err(InterlockError::PhantomFaultLocked {
                channel: channel.get(),
                reason,
            });
        }
        if entry.state.phantom_state != PhantomState::On {
            return Err(InterlockError::PhantomTransitionActive {
                channel: channel.get(),
                state: entry.state.phantom_state,
            });
        }
        if !entry.state.preamp_muted {
            return Err(InterlockError::PhantomBlockedByMute {
                channel: channel.get(),
            });
        }
        Ok(())
    }

    fn push_event(
        &mut self,
        channel: ChannelId,
        timestamp_ms: u64,
        kind: InterlockEventKind,
        detail: String,
    ) {
        if self.events.len() == self.max_events {
            self.events.remove(0);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.events.push(InterlockEvent {
            seq,
            channel,
            timestamp_ms,
            kind,
            detail,
        });
    }
}

fn fnv_u8(mut hash: u64, value: u8) -> u64 {
    hash ^= u64::from(value);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv_u16(hash: u64, value: u16) -> u64 {
    let bytes = value.to_le_bytes();
    let h = fnv_u8(hash, bytes[0]);
    fnv_u8(h, bytes[1])
}

#[cfg(test)]
mod tests;
