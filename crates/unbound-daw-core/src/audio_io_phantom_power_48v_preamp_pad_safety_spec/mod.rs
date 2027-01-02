use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_RAMP_UP_MS: u64 = 500;
const DEFAULT_RAMP_DOWN_MS: u64 = 1500;
const DEFAULT_NOMINAL_VOLTAGE_V: f64 = 48.0;
const DEFAULT_MIN_SAFE_VOLTAGE_V: f64 = 44.0;
const DEFAULT_MAX_SAFE_VOLTAGE_V: f64 = 52.0;
const DEFAULT_MAX_CHANNEL_CURRENT_MA: f64 = 10.0;
const DEFAULT_BANK_CURRENT_BUDGET_MA: f64 = 40.0;
const DEFAULT_UNPLUG_SAFE_VOLTAGE_V: f64 = 5.0;
const DEFAULT_PAD_SWITCH_MUTE_HOLD_MS: u64 = 80;
const DEFAULT_CLIP_THRESHOLD_DBFS: f64 = -0.5;
const DEFAULT_CLIP_CONSECUTIVE_FRAMES: u32 = 3;
const DEFAULT_MIN_GAIN_DB: f64 = 0.0;
const DEFAULT_MAX_GAIN_DB: f64 = 65.0;
const DEFAULT_GAIN_STEP_DB: f64 = 0.5;
const DEFAULT_THERMAL_WARNING_C: f64 = 75.0;
const DEFAULT_MAX_EVENT_LOG_LEN: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u32);

impl fmt::Display for ChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "通道#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorType {
    Xlr,
    TrsLine,
    TsInstrument,
    ComboXlrTrs,
}

impl ConnectorType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Xlr => "XLR 平衡卡农",
            Self::TrsLine => "TRS 平衡线路",
            Self::TsInstrument => "TS 非平衡乐器",
            Self::ComboXlrTrs => "Combo 复合接口",
        }
    }

    pub fn supports_phantom_48v(self, plug: PlugState) -> bool {
        match self {
            Self::Xlr => matches!(plug, PlugState::XlrPlugged | PlugState::Unplugged),
            Self::TrsLine | Self::TsInstrument => false,
            Self::ComboXlrTrs => matches!(plug, PlugState::XlrPlugged | PlugState::Unplugged),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlugState {
    Unplugged,
    XlrPlugged,
    TrsPlugged,
    TsPlugged,
}

impl PlugState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unplugged => "未插入",
            Self::XlrPlugged => "已插入 XLR",
            Self::TrsPlugged => "已插入 TRS",
            Self::TsPlugged => "已插入 TS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MicrophoneProfile {
    Unknown,
    CondenserActive,
    DynamicMovingCoil,
    RibbonPassive,
    RibbonActive,
    DirectBoxPassive,
    DirectBoxActive,
    LineSource,
}

impl MicrophoneProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unknown => "未知设备",
            Self::CondenserActive => "电容话筒（需 48V）",
            Self::DynamicMovingCoil => "动圈话筒",
            Self::RibbonPassive => "无源铝带话筒（禁 48V）",
            Self::RibbonActive => "有源铝带话筒（需 48V）",
            Self::DirectBoxPassive => "无源 DI 盒",
            Self::DirectBoxActive => "有源 DI 盒（需 48V）",
            Self::LineSource => "线路音源（禁 48V）",
        }
    }

    pub fn requires_phantom_48v(self) -> bool {
        matches!(
            self,
            Self::CondenserActive | Self::RibbonActive | Self::DirectBoxActive
        )
    }

    pub fn forbids_phantom_48v(self) -> bool {
        matches!(self, Self::RibbonPassive | Self::LineSource)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadAttenuation {
    Bypass,
    Pad10Db,
    Pad20Db,
    Pad30Db,
}

impl PadAttenuation {
    pub fn attenuation_db(self) -> f64 {
        match self {
            Self::Bypass => 0.0,
            Self::Pad10Db => -10.0,
            Self::Pad20Db => -20.0,
            Self::Pad30Db => -30.0,
        }
    }

    pub fn next_stronger(self) -> Self {
        match self {
            Self::Bypass => Self::Pad10Db,
            Self::Pad10Db => Self::Pad20Db,
            Self::Pad20Db | Self::Pad30Db => Self::Pad30Db,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "0 dB（直通）",
            Self::Pad10Db => "-10 dB 衰减",
            Self::Pad20Db => "-20 dB 衰减",
            Self::Pad30Db => "-30 dB 衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhantomState {
    Off,
    RampingUp,
    On,
    RampingDown,
    FaultLocked,
}

impl PhantomState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "已关闭",
            Self::RampingUp => "缓启动升压中",
            Self::On => "已开启（48V）",
            Self::RampingDown => "安全泄放降压中",
            Self::FaultLocked => "故障锁定",
        }
    }

    pub fn is_energized(self) -> bool {
        matches!(self, Self::RampingUp | Self::On)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreampPolarity {
    Normal,
    Inverted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SafetySeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HardwareFault {
    OverCurrent { measured_ma: f64, limit_ma: f64 },
    UnderVoltage { measured_v: f64, min_v: f64 },
    OverVoltage { measured_v: f64, max_v: f64 },
    ShortCircuit,
    GroundFault,
    ThermalWarning { temperature_c: f64, limit_c: f64 },
}

impl fmt::Display for HardwareFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OverCurrent {
                measured_ma,
                limit_ma,
            } => write!(
                f,
                "幻象供电过流（实测 {:.2} mA，上限 {:.2} mA）",
                measured_ma, limit_ma
            ),
            Self::UnderVoltage { measured_v, min_v } => write!(
                f,
                "幻象供电欠压（实测 {:.2} V，下限 {:.2} V）",
                measured_v, min_v
            ),
            Self::OverVoltage { measured_v, max_v } => write!(
                f,
                "幻象供电过压（实测 {:.2} V，上限 {:.2} V）",
                measured_v, max_v
            ),
            Self::ShortCircuit => write!(f, "检测到输出短路"),
            Self::GroundFault => write!(f, "检测到接地故障"),
            Self::ThermalWarning {
                temperature_c,
                limit_c,
            } => write!(
                f,
                "供电模块过温（实测 {:.1} ℃，阈值 {:.1} ℃）",
                temperature_c, limit_c
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterlockPolicy {
    pub ramp_up_ms: u64,
    pub ramp_down_ms: u64,
    pub nominal_voltage_v: f64,
    pub min_safe_voltage_v: f64,
    pub max_safe_voltage_v: f64,
    pub max_channel_current_ma: f64,
    pub total_bank_current_budget_ma: f64,
    pub unplug_safe_voltage_v: f64,
    pub auto_mute_during_transition: bool,
    pub pad_switch_mute_hold_ms: u64,
    pub clip_threshold_dbfs: f64,
    pub clip_consecutive_frames: u32,
    pub pad_auto_suggest_enabled: bool,
    pub block_ribbon_passive_48v: bool,
    pub require_mute_before_48v_toggle: bool,
    pub min_gain_db: f64,
    pub max_gain_db_with_pad_off: f64,
    pub gain_step_db: f64,
    pub thermal_warning_c: f64,
    pub max_event_log_len: usize,
}

impl Default for InterlockPolicy {
    fn default() -> Self {
        Self {
            ramp_up_ms: DEFAULT_RAMP_UP_MS,
            ramp_down_ms: DEFAULT_RAMP_DOWN_MS,
            nominal_voltage_v: DEFAULT_NOMINAL_VOLTAGE_V,
            min_safe_voltage_v: DEFAULT_MIN_SAFE_VOLTAGE_V,
            max_safe_voltage_v: DEFAULT_MAX_SAFE_VOLTAGE_V,
            max_channel_current_ma: DEFAULT_MAX_CHANNEL_CURRENT_MA,
            total_bank_current_budget_ma: DEFAULT_BANK_CURRENT_BUDGET_MA,
            unplug_safe_voltage_v: DEFAULT_UNPLUG_SAFE_VOLTAGE_V,
            auto_mute_during_transition: true,
            pad_switch_mute_hold_ms: DEFAULT_PAD_SWITCH_MUTE_HOLD_MS,
            clip_threshold_dbfs: DEFAULT_CLIP_THRESHOLD_DBFS,
            clip_consecutive_frames: DEFAULT_CLIP_CONSECUTIVE_FRAMES,
            pad_auto_suggest_enabled: true,
            block_ribbon_passive_48v: true,
            require_mute_before_48v_toggle: true,
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db_with_pad_off: DEFAULT_MAX_GAIN_DB,
            gain_step_db: DEFAULT_GAIN_STEP_DB,
            thermal_warning_c: DEFAULT_THERMAL_WARNING_C,
            max_event_log_len: DEFAULT_MAX_EVENT_LOG_LEN,
        }
    }
}

impl InterlockPolicy {
    pub fn validate(&self) -> Result<(), InterlockError> {
        if self.ramp_up_ms == 0 || self.ramp_down_ms == 0 {
            return Err(InterlockError::InvalidPolicy(
                "升压与泄放时间必须大于 0 毫秒".to_string(),
            ));
        }
        if !self.nominal_voltage_v.is_finite()
            || !self.min_safe_voltage_v.is_finite()
            || !self.max_safe_voltage_v.is_finite()
            || !self.unplug_safe_voltage_v.is_finite()
        {
            return Err(InterlockError::InvalidPolicy(
                "电压阈值必须为有限数值".to_string(),
            ));
        }
        if self.min_safe_voltage_v <= 0.0
            || self.min_safe_voltage_v >= self.nominal_voltage_v
            || self.nominal_voltage_v >= self.max_safe_voltage_v
        {
            return Err(InterlockError::InvalidPolicy(
                "必须满足 0 < 最低安全电压 < 标称电压 < 最高安全电压".to_string(),
            ));
        }
        if self.unplug_safe_voltage_v < 0.0 || self.unplug_safe_voltage_v >= self.min_safe_voltage_v
        {
            return Err(InterlockError::InvalidPolicy(
                "安全热插拔电压阈值必须非负且低于最低安全工作电压".to_string(),
            ));
        }
        if !self.max_channel_current_ma.is_finite()
            || !self.total_bank_current_budget_ma.is_finite()
            || self.max_channel_current_ma <= 0.0
            || self.total_bank_current_budget_ma < self.max_channel_current_ma
        {
            return Err(InterlockError::InvalidPolicy(
                "总电流预算必须为有限正数且不小于单通道电流上限".to_string(),
            ));
        }
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db_with_pad_off.is_finite()
            || !self.gain_step_db.is_finite()
            || self.min_gain_db >= self.max_gain_db_with_pad_off
            || self.gain_step_db <= 0.0
        {
            return Err(InterlockError::InvalidPolicy(
                "话放增益范围与步进必须为有效有限数值".to_string(),
            ));
        }
        if !self.clip_threshold_dbfs.is_finite() || self.clip_consecutive_frames == 0 {
            return Err(InterlockError::InvalidPolicy(
                "削波检测阈值与连续帧数无效".to_string(),
            ));
        }
        if !self.thermal_warning_c.is_finite() || self.thermal_warning_c <= 0.0 {
            return Err(InterlockError::InvalidPolicy(
                "过温告警阈值必须为正数".to_string(),
            ));
        }
        if self.max_event_log_len == 0 {
            return Err(InterlockError::InvalidPolicy(
                "审计日志容量必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelSafetyState {
    pub id: ChannelId,
    pub label: String,
    pub connector: ConnectorType,
    pub plug_state: PlugState,
    pub mic_profile: MicrophoneProfile,
    pub phantom_state: PhantomState,
    pub phantom_voltage_v: f64,
    pub phantom_current_ma: f64,
    pub phantom_elapsed_ms: u64,
    pub pad: PadAttenuation,
    pub gain_db: f64,
    pub muted: bool,
    pub auto_muted_by_interlock: bool,
    pub mute_hold_remaining_ms: u64,
    pub polarity: PreampPolarity,
    pub high_pass_enabled: bool,
    pub peak_dbfs: f64,
    pub clip_streak: u32,
    pub fault_code: Option<HardwareFault>,
    pub last_pad_switch_ms: Option<u64>,
    pub user_override_ack: bool,
}

impl ChannelSafetyState {
    pub fn effective_gain_db(&self) -> f64 {
        self.gain_db + self.pad.attenuation_db()
    }

    pub fn is_effectually_muted(&self) -> bool {
        self.muted || self.auto_muted_by_interlock
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhantomTransitionPlan {
    pub channel: ChannelId,
    pub target_state: PhantomState,
    pub duration_ms: u64,
    pub mute_hold_ms: u64,
    pub projected_bank_current_ma: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetyAdvisory {
    pub channel: ChannelId,
    pub severity: SafetySeverity,
    pub message: String,
    pub suggested_pad: Option<PadAttenuation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SafetyEvent {
    PhantomRampUpStarted {
        channel: ChannelId,
        timestamp_ms: u64,
    },
    PhantomEnabled {
        channel: ChannelId,
        timestamp_ms: u64,
        voltage_v: f64,
    },
    PhantomRampDownStarted {
        channel: ChannelId,
        timestamp_ms: u64,
    },
    PhantomDisabled {
        channel: ChannelId,
        timestamp_ms: u64,
    },
    PadChanged {
        channel: ChannelId,
        timestamp_ms: u64,
        from: PadAttenuation,
        to: PadAttenuation,
        gain_compensated_db: f64,
    },
    AutoMuteEngaged {
        channel: ChannelId,
        timestamp_ms: u64,
        hold_ms: u64,
    },
    AutoMuteReleased {
        channel: ChannelId,
        timestamp_ms: u64,
    },
    FaultTripped {
        channel: ChannelId,
        timestamp_ms: u64,
        fault: HardwareFault,
    },
    FaultCleared {
        channel: ChannelId,
        timestamp_ms: u64,
    },
    EmergencyAllOff {
        timestamp_ms: u64,
        affected_count: usize,
    },
    HotUnplugWarning {
        channel: ChannelId,
        timestamp_ms: u64,
        voltage_v: f64,
    },
    PadSuggestionIssued {
        channel: ChannelId,
        timestamp_ms: u64,
        suggested: PadAttenuation,
        peak_dbfs: f64,
    },
    ProfileUpdated {
        channel: ChannelId,
        timestamp_ms: u64,
        profile: MicrophoneProfile,
    },
    PlugStateChanged {
        channel: ChannelId,
        timestamp_ms: u64,
        plug: PlugState,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SafetySnapshot {
    pub total_channels: usize,
    pub active_phantom_channels: BTreeSet<ChannelId>,
    pub faulted_channels: BTreeSet<ChannelId>,
    pub projected_bank_current_ma: f64,
    pub bank_headroom_ma: f64,
    pub linked_group_count: usize,
    pub event_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InterlockError {
    ChannelNotFound(ChannelId),
    DuplicateChannel(ChannelId),
    InvalidPolicy(String),
    InvalidTelemetry(String),
    InvalidGainDb {
        channel: ChannelId,
        gain_db: f64,
    },
    ConnectorIncompatibleWith48v {
        channel: ChannelId,
        connector: ConnectorType,
        plug: PlugState,
    },
    PassiveRibbonBlocked {
        channel: ChannelId,
    },
    LineSourceBlocked {
        channel: ChannelId,
    },
    UnknownMicRequiresAck {
        channel: ChannelId,
    },
    MuteRequiredBeforeTransition {
        channel: ChannelId,
    },
    ChannelFaultLocked {
        channel: ChannelId,
        fault: HardwareFault,
    },
    BankCurrentBudgetExceeded {
        channel: ChannelId,
        projected_ma: f64,
        budget_ma: f64,
    },
    TransitionInProgress {
        channel: ChannelId,
        state: PhantomState,
    },
    UnsafeFaultClearVoltage {
        channel: ChannelId,
        voltage_v: f64,
    },
    NoActiveFault {
        channel: ChannelId,
    },
    PadSwitchLockedDuringFault {
        channel: ChannelId,
    },
}

impl fmt::Display for InterlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelNotFound(id) => write!(f, "未找到{}", id),
            Self::DuplicateChannel(id) => write!(f, "{}重复注册", id),
            Self::InvalidPolicy(msg) => write!(f, "安全互锁策略无效：{}", msg),
            Self::InvalidTelemetry(msg) => write!(f, "遥测数据无效：{}", msg),
            Self::InvalidGainDb { channel, gain_db } => {
                write!(f, "{}增益值无效：{:.1} dB", channel, gain_db)
            }
            Self::ConnectorIncompatibleWith48v {
                channel,
                connector,
                plug,
            } => write!(
                f,
                "{}接口与 48V 不兼容（接口：{}，插头：{}）",
                channel,
                connector.label_zh(),
                plug.label_zh()
            ),
            Self::PassiveRibbonBlocked { channel } => {
                write!(
                    f,
                    "{}接入无源铝带话筒，已拦截 48V 开启以防烧毁振膜",
                    channel
                )
            }
            Self::LineSourceBlocked { channel } => {
                write!(f, "{}接入线路音源，禁止开启 48V 幻象供电", channel)
            }
            Self::UnknownMicRequiresAck { channel } => {
                write!(f, "{}设备类型未知，须先确认安全风险后方可开启 48V", channel)
            }
            Self::MuteRequiredBeforeTransition { channel } => {
                write!(f, "{}切换 48V 前须先静音或启用自动静音互锁", channel)
            }
            Self::ChannelFaultLocked { channel, fault } => {
                write!(f, "{}处于故障锁定状态：{}", channel, fault)
            }
            Self::BankCurrentBudgetExceeded {
                channel,
                projected_ma,
                budget_ma,
            } => write!(
                f,
                "{}开启 48V 将超出供电组电流预算（预计 {:.2} mA，上限 {:.2} mA）",
                channel, projected_ma, budget_ma
            ),
            Self::TransitionInProgress { channel, state } => {
                write!(f, "{}正在执行供电状态切换：{}", channel, state.label_zh())
            }
            Self::UnsafeFaultClearVoltage { channel, voltage_v } => write!(
                f,
                "{}残余电压过高（{:.2} V），泄放完成后方可清除故障锁",
                channel, voltage_v
            ),
            Self::NoActiveFault { channel } => write!(f, "{}当前无活动故障", channel),
            Self::PadSwitchLockedDuringFault { channel } => {
                write!(f, "{}故障锁定期间禁止切换话放衰减档位", channel)
            }
        }
    }
}

impl Error for InterlockError {}

#[derive(Debug, Clone)]
pub struct PhantomPadInterlockController {
    policy: InterlockPolicy,
    channels: BTreeMap<ChannelId, ChannelSafetyState>,
    linked_groups: BTreeMap<u32, BTreeSet<ChannelId>>,
    events: Vec<SafetyEvent>,
}

impl PhantomPadInterlockController {
    pub fn new(policy: InterlockPolicy) -> Result<Self, InterlockError> {
        policy.validate()?;
        Ok(Self {
            policy,
            channels: BTreeMap::new(),
            linked_groups: BTreeMap::new(),
            events: Vec::new(),
        })
    }

    pub fn policy(&self) -> &InterlockPolicy {
        &self.policy
    }

    pub fn register_channel(
        &mut self,
        id: ChannelId,
        label: String,
        connector: ConnectorType,
        plug_state: PlugState,
        mic_profile: MicrophoneProfile,
    ) -> Result<(), InterlockError> {
        if self.channels.contains_key(&id) {
            return Err(InterlockError::DuplicateChannel(id));
        }
        let state = ChannelSafetyState {
            id,
            label,
            connector,
            plug_state,
            mic_profile,
            phantom_state: PhantomState::Off,
            phantom_voltage_v: 0.0,
            phantom_current_ma: 0.0,
            phantom_elapsed_ms: 0,
            pad: PadAttenuation::Bypass,
            gain_db: self.policy.min_gain_db,
            muted: false,
            auto_muted_by_interlock: false,
            mute_hold_remaining_ms: 0,
            polarity: PreampPolarity::Normal,
            high_pass_enabled: false,
            peak_dbfs: -120.0,
            clip_streak: 0,
            fault_code: None,
            last_pad_switch_ms: None,
            user_override_ack: false,
        };
        self.channels.insert(id, state);
        Ok(())
    }

    pub fn channel(&self, id: ChannelId) -> Result<&ChannelSafetyState, InterlockError> {
        self.channels
            .get(&id)
            .ok_or(InterlockError::ChannelNotFound(id))
    }

    pub fn link_channels(
        &mut self,
        group_id: u32,
        ids: &[ChannelId],
    ) -> Result<(), InterlockError> {
        let mut group = BTreeSet::new();
        for &id in ids {
            if !self.channels.contains_key(&id) {
                return Err(InterlockError::ChannelNotFound(id));
            }
            group.insert(id);
        }
        if !group.is_empty() {
            self.linked_groups.insert(group_id, group);
        }
        Ok(())
    }

    pub fn unlink_group(&mut self, group_id: u32) -> bool {
        self.linked_groups.remove(&group_id).is_some()
    }

    pub fn linked_groups(&self) -> &BTreeMap<u32, BTreeSet<ChannelId>> {
        &self.linked_groups
    }

    pub fn set_microphone_profile(
        &mut self,
        id: ChannelId,
        profile: MicrophoneProfile,
        ack_unknown: bool,
        now_ms: u64,
    ) -> Result<(), InterlockError> {
        let should_disarm = {
            let ch = self
                .channels
                .get_mut(&id)
                .ok_or(InterlockError::ChannelNotFound(id))?;
            ch.mic_profile = profile;
            ch.user_override_ack = ack_unknown;
            profile.forbids_phantom_48v() && ch.phantom_state.is_energized()
        };
        self.push_event(SafetyEvent::ProfileUpdated {
            channel: id,
            timestamp_ms: now_ms,
            profile,
        });
        if should_disarm {
            self.begin_ramp_down(id, now_ms);
        }
        Ok(())
    }

    pub fn update_plug_state(
        &mut self,
        id: ChannelId,
        plug: PlugState,
        now_ms: u64,
    ) -> Result<(), InterlockError> {
        let (warn_voltage, start_discharge) = {
            let ch = self
                .channels
                .get_mut(&id)
                .ok_or(InterlockError::ChannelNotFound(id))?;
            let was_energized = ch.phantom_state.is_energized();
            let incompatible_plug = !ch.connector.supports_phantom_48v(plug);
            let unplugged_hot = plug == PlugState::Unplugged
                && ch.phantom_voltage_v > self.policy.unplug_safe_voltage_v;
            ch.plug_state = plug;
            let warn = if unplugged_hot
                || (incompatible_plug && ch.phantom_voltage_v > self.policy.unplug_safe_voltage_v)
            {
                Some(ch.phantom_voltage_v)
            } else {
                None
            };
            let discharge = was_energized && (plug == PlugState::Unplugged || incompatible_plug);
            (warn, discharge)
        };
        self.push_event(SafetyEvent::PlugStateChanged {
            channel: id,
            timestamp_ms: now_ms,
            plug,
        });
        if let Some(voltage_v) = warn_voltage {
            self.push_event(SafetyEvent::HotUnplugWarning {
                channel: id,
                timestamp_ms: now_ms,
                voltage_v,
            });
        }
        if start_discharge {
            self.begin_ramp_down(id, now_ms);
        }
        Ok(())
    }

    pub fn request_phantom_enable(
        &mut self,
        id: ChannelId,
        now_ms: u64,
    ) -> Result<PhantomTransitionPlan, InterlockError> {
        let projected_bank_current_ma = self.projected_bank_current_with_channel(id);
        {
            let ch = self
                .channels
                .get(&id)
                .ok_or(InterlockError::ChannelNotFound(id))?;
            if let Some(fault) = ch.fault_code {
                return Err(InterlockError::ChannelFaultLocked { channel: id, fault });
            }
            if matches!(
                ch.phantom_state,
                PhantomState::RampingUp | PhantomState::RampingDown
            ) {
                return Err(InterlockError::TransitionInProgress {
                    channel: id,
                    state: ch.phantom_state,
                });
            }
            if ch.phantom_state == PhantomState::On {
                return Ok(PhantomTransitionPlan {
                    channel: id,
                    target_state: PhantomState::On,
                    duration_ms: 0,
                    mute_hold_ms: 0,
                    projected_bank_current_ma: self.total_projected_bank_current_ma(),
                });
            }
            if !ch.connector.supports_phantom_48v(ch.plug_state) {
                return Err(InterlockError::ConnectorIncompatibleWith48v {
                    channel: id,
                    connector: ch.connector,
                    plug: ch.plug_state,
                });
            }
            if self.policy.block_ribbon_passive_48v
                && ch.mic_profile == MicrophoneProfile::RibbonPassive
            {
                return Err(InterlockError::PassiveRibbonBlocked { channel: id });
            }
            if ch.mic_profile == MicrophoneProfile::LineSource {
                return Err(InterlockError::LineSourceBlocked { channel: id });
            }
            if ch.mic_profile == MicrophoneProfile::Unknown && !ch.user_override_ack {
                return Err(InterlockError::UnknownMicRequiresAck { channel: id });
            }
            if self.policy.require_mute_before_48v_toggle
                && !self.policy.auto_mute_during_transition
                && !ch.muted
            {
                return Err(InterlockError::MuteRequiredBeforeTransition { channel: id });
            }
            if projected_bank_current_ma > self.policy.total_bank_current_budget_ma {
                return Err(InterlockError::BankCurrentBudgetExceeded {
                    channel: id,
                    projected_ma: projected_bank_current_ma,
                    budget_ma: self.policy.total_bank_current_budget_ma,
                });
            }
        }

        let mute_hold_ms = if self.policy.auto_mute_during_transition {
            self.policy.ramp_up_ms
        } else {
            0
        };
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.phantom_state = PhantomState::RampingUp;
            ch.phantom_elapsed_ms = 0;
            if mute_hold_ms > 0 {
                ch.auto_muted_by_interlock = true;
                ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.max(mute_hold_ms);
            }
        }
        self.push_event(SafetyEvent::PhantomRampUpStarted {
            channel: id,
            timestamp_ms: now_ms,
        });
        if mute_hold_ms > 0 {
            self.push_event(SafetyEvent::AutoMuteEngaged {
                channel: id,
                timestamp_ms: now_ms,
                hold_ms: mute_hold_ms,
            });
        }

        Ok(PhantomTransitionPlan {
            channel: id,
            target_state: PhantomState::On,
            duration_ms: self.policy.ramp_up_ms,
            mute_hold_ms,
            projected_bank_current_ma,
        })
    }

    pub fn request_phantom_disable(
        &mut self,
        id: ChannelId,
        now_ms: u64,
    ) -> Result<PhantomTransitionPlan, InterlockError> {
        {
            let ch = self
                .channels
                .get(&id)
                .ok_or(InterlockError::ChannelNotFound(id))?;
            if ch.phantom_state == PhantomState::Off {
                return Ok(PhantomTransitionPlan {
                    channel: id,
                    target_state: PhantomState::Off,
                    duration_ms: 0,
                    mute_hold_ms: 0,
                    projected_bank_current_ma: self.total_projected_bank_current_ma(),
                });
            }
            if self.policy.require_mute_before_48v_toggle
                && !self.policy.auto_mute_during_transition
                && !ch.muted
            {
                return Err(InterlockError::MuteRequiredBeforeTransition { channel: id });
            }
        }

        let mute_hold_ms = self.begin_ramp_down(id, now_ms);
        Ok(PhantomTransitionPlan {
            channel: id,
            target_state: PhantomState::Off,
            duration_ms: self.policy.ramp_down_ms,
            mute_hold_ms,
            projected_bank_current_ma: self.total_projected_bank_current_ma(),
        })
    }

    pub fn set_pad(
        &mut self,
        id: ChannelId,
        pad: PadAttenuation,
        compensate_gain: bool,
        now_ms: u64,
    ) -> Result<f64, InterlockError> {
        let min_gain = self.policy.min_gain_db;
        let max_gain = self.policy.max_gain_db_with_pad_off;
        let step = self.policy.gain_step_db;
        let hold_ms = if self.policy.auto_mute_during_transition {
            self.policy.pad_switch_mute_hold_ms
        } else {
            0
        };

        let (from, new_gain, changed) = {
            let ch = self
                .channels
                .get_mut(&id)
                .ok_or(InterlockError::ChannelNotFound(id))?;
            if ch.fault_code.is_some() {
                return Err(InterlockError::PadSwitchLockedDuringFault { channel: id });
            }
            let from = ch.pad;
            if from == pad {
                return Ok(ch.gain_db);
            }
            let delta = from.attenuation_db() - pad.attenuation_db();
            let raw_gain = if compensate_gain {
                ch.gain_db + delta
            } else {
                ch.gain_db
            };
            let snapped = (raw_gain / step).round() * step;
            let clamped = snapped.clamp(min_gain, max_gain);
            ch.pad = pad;
            ch.gain_db = clamped;
            ch.clip_streak = 0;
            ch.last_pad_switch_ms = Some(now_ms);
            if hold_ms > 0 {
                ch.auto_muted_by_interlock = true;
                ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.max(hold_ms);
            }
            (from, clamped, true)
        };

        if changed {
            if hold_ms > 0 {
                self.push_event(SafetyEvent::AutoMuteEngaged {
                    channel: id,
                    timestamp_ms: now_ms,
                    hold_ms,
                });
            }
            self.push_event(SafetyEvent::PadChanged {
                channel: id,
                timestamp_ms: now_ms,
                from,
                to: pad,
                gain_compensated_db: new_gain,
            });
        }
        Ok(new_gain)
    }

    pub fn set_gain_db(&mut self, id: ChannelId, gain_db: f64) -> Result<f64, InterlockError> {
        if !gain_db.is_finite()
            || gain_db < self.policy.min_gain_db
            || gain_db > self.policy.max_gain_db_with_pad_off
        {
            return Err(InterlockError::InvalidGainDb {
                channel: id,
                gain_db,
            });
        }
        let snapped = (gain_db / self.policy.gain_step_db).round() * self.policy.gain_step_db;
        let clamped = snapped.clamp(
            self.policy.min_gain_db,
            self.policy.max_gain_db_with_pad_off,
        );
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.gain_db = clamped;
        Ok(clamped)
    }

    pub fn set_muted(&mut self, id: ChannelId, muted: bool) -> Result<(), InterlockError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.muted = muted;
        Ok(())
    }

    pub fn set_polarity(
        &mut self,
        id: ChannelId,
        polarity: PreampPolarity,
    ) -> Result<(), InterlockError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.polarity = polarity;
        Ok(())
    }

    pub fn set_high_pass(&mut self, id: ChannelId, enabled: bool) -> Result<(), InterlockError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.high_pass_enabled = enabled;
        Ok(())
    }

    pub fn tick(&mut self, delta_ms: u64, now_ms: u64) -> Vec<SafetyEvent> {
        let mut emitted = Vec::new();
        let ids: Vec<ChannelId> = self.channels.keys().copied().collect();
        for id in ids {
            if let Some(ch) = self.channels.get_mut(&id) {
                match ch.phantom_state {
                    PhantomState::RampingUp => {
                        ch.phantom_elapsed_ms = ch.phantom_elapsed_ms.saturating_add(delta_ms);
                        let ratio = (ch.phantom_elapsed_ms as f64 / self.policy.ramp_up_ms as f64)
                            .clamp(0.0, 1.0);
                        ch.phantom_voltage_v = self.policy.nominal_voltage_v * ratio;
                        if ch.phantom_elapsed_ms >= self.policy.ramp_up_ms {
                            ch.phantom_state = PhantomState::On;
                            ch.phantom_voltage_v = self.policy.nominal_voltage_v;
                            ch.phantom_elapsed_ms = 0;
                            emitted.push(SafetyEvent::PhantomEnabled {
                                channel: id,
                                timestamp_ms: now_ms,
                                voltage_v: ch.phantom_voltage_v,
                            });
                        }
                    }
                    PhantomState::RampingDown => {
                        ch.phantom_elapsed_ms = ch.phantom_elapsed_ms.saturating_add(delta_ms);
                        let ratio = (ch.phantom_elapsed_ms as f64
                            / self.policy.ramp_down_ms as f64)
                            .clamp(0.0, 1.0);
                        ch.phantom_voltage_v = self.policy.nominal_voltage_v * (1.0 - ratio);
                        if ch.phantom_elapsed_ms >= self.policy.ramp_down_ms {
                            ch.phantom_state = PhantomState::Off;
                            ch.phantom_voltage_v = 0.0;
                            ch.phantom_current_ma = 0.0;
                            ch.phantom_elapsed_ms = 0;
                            emitted.push(SafetyEvent::PhantomDisabled {
                                channel: id,
                                timestamp_ms: now_ms,
                            });
                        }
                    }
                    PhantomState::FaultLocked => {
                        if ch.phantom_voltage_v > 0.0 {
                            let decay = self.policy.nominal_voltage_v
                                * (delta_ms as f64 / self.policy.ramp_down_ms as f64);
                            ch.phantom_voltage_v = (ch.phantom_voltage_v - decay).max(0.0);
                            if ch.phantom_voltage_v == 0.0 {
                                ch.phantom_current_ma = 0.0;
                            }
                        }
                    }
                    PhantomState::Off | PhantomState::On => {}
                }

                if ch.auto_muted_by_interlock {
                    ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.saturating_sub(delta_ms);
                    let in_transition = matches!(
                        ch.phantom_state,
                        PhantomState::RampingUp | PhantomState::RampingDown
                    );
                    if ch.mute_hold_remaining_ms == 0 && !in_transition {
                        ch.auto_muted_by_interlock = false;
                        emitted.push(SafetyEvent::AutoMuteReleased {
                            channel: id,
                            timestamp_ms: now_ms,
                        });
                    }
                }
            }
        }
        for event in &emitted {
            self.push_event(event.clone());
        }
        emitted
    }

    pub fn ingest_telemetry(
        &mut self,
        id: ChannelId,
        voltage_v: f64,
        current_ma: f64,
        peak_dbfs: f64,
        temperature_c: f64,
        now_ms: u64,
    ) -> Result<Vec<SafetyEvent>, InterlockError> {
        if !voltage_v.is_finite()
            || !current_ma.is_finite()
            || !peak_dbfs.is_finite()
            || !temperature_c.is_finite()
            || voltage_v < 0.0
            || current_ma < 0.0
        {
            return Err(InterlockError::InvalidTelemetry(
                "电压、电流、峰值电平或温度包含非有限值或非法负值".to_string(),
            ));
        }

        let mut emitted = Vec::new();
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.phantom_voltage_v = voltage_v;
        ch.phantom_current_ma = current_ma;
        ch.peak_dbfs = peak_dbfs;

        let detected_fault = if current_ma > self.policy.max_channel_current_ma {
            Some(HardwareFault::OverCurrent {
                measured_ma: current_ma,
                limit_ma: self.policy.max_channel_current_ma,
            })
        } else if ch.phantom_state == PhantomState::On && voltage_v < self.policy.min_safe_voltage_v
        {
            Some(HardwareFault::UnderVoltage {
                measured_v: voltage_v,
                min_v: self.policy.min_safe_voltage_v,
            })
        } else if voltage_v > self.policy.max_safe_voltage_v {
            Some(HardwareFault::OverVoltage {
                measured_v: voltage_v,
                max_v: self.policy.max_safe_voltage_v,
            })
        } else if temperature_c >= self.policy.thermal_warning_c {
            Some(HardwareFault::ThermalWarning {
                temperature_c,
                limit_c: self.policy.thermal_warning_c,
            })
        } else {
            None
        };

        if let Some(fault) = detected_fault {
            ch.fault_code = Some(fault);
            ch.phantom_state = PhantomState::FaultLocked;
            ch.phantom_elapsed_ms = 0;
            ch.auto_muted_by_interlock = true;
            ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.max(self.policy.ramp_down_ms);
            emitted.push(SafetyEvent::FaultTripped {
                channel: id,
                timestamp_ms: now_ms,
                fault,
            });
            emitted.push(SafetyEvent::AutoMuteEngaged {
                channel: id,
                timestamp_ms: now_ms,
                hold_ms: self.policy.ramp_down_ms,
            });
        }

        if peak_dbfs >= self.policy.clip_threshold_dbfs {
            ch.clip_streak = ch.clip_streak.saturating_add(1);
            if self.policy.pad_auto_suggest_enabled
                && ch.clip_streak >= self.policy.clip_consecutive_frames
                && ch.pad != PadAttenuation::Pad30Db
            {
                let suggested = ch.pad.next_stronger();
                emitted.push(SafetyEvent::PadSuggestionIssued {
                    channel: id,
                    timestamp_ms: now_ms,
                    suggested,
                    peak_dbfs,
                });
            }
        } else {
            ch.clip_streak = 0;
        }

        for event in &emitted {
            self.push_event(event.clone());
        }
        Ok(emitted)
    }

    pub fn inject_fault(
        &mut self,
        id: ChannelId,
        fault: HardwareFault,
        now_ms: u64,
    ) -> Result<(), InterlockError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        ch.fault_code = Some(fault);
        ch.phantom_state = PhantomState::FaultLocked;
        ch.phantom_elapsed_ms = 0;
        ch.auto_muted_by_interlock = true;
        ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.max(self.policy.ramp_down_ms);
        self.push_event(SafetyEvent::FaultTripped {
            channel: id,
            timestamp_ms: now_ms,
            fault,
        });
        Ok(())
    }

    pub fn clear_fault(&mut self, id: ChannelId, now_ms: u64) -> Result<(), InterlockError> {
        let ch = self
            .channels
            .get_mut(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        if ch.fault_code.is_none() {
            return Err(InterlockError::NoActiveFault { channel: id });
        }
        if ch.phantom_voltage_v > self.policy.unplug_safe_voltage_v {
            return Err(InterlockError::UnsafeFaultClearVoltage {
                channel: id,
                voltage_v: ch.phantom_voltage_v,
            });
        }
        ch.fault_code = None;
        ch.phantom_state = PhantomState::Off;
        ch.phantom_voltage_v = 0.0;
        ch.phantom_current_ma = 0.0;
        ch.phantom_elapsed_ms = 0;
        self.push_event(SafetyEvent::FaultCleared {
            channel: id,
            timestamp_ms: now_ms,
        });
        Ok(())
    }

    pub fn emergency_all_off(&mut self, now_ms: u64) -> usize {
        let ids: Vec<ChannelId> = self
            .channels
            .iter()
            .filter(|(_, ch)| ch.phantom_state.is_energized())
            .map(|(&id, _)| id)
            .collect();
        let count = ids.len();
        for id in ids {
            self.begin_ramp_down(id, now_ms);
        }
        self.push_event(SafetyEvent::EmergencyAllOff {
            timestamp_ms: now_ms,
            affected_count: count,
        });
        count
    }

    pub fn total_projected_bank_current_ma(&self) -> f64 {
        let active_count = self
            .channels
            .values()
            .filter(|ch| ch.phantom_state.is_energized())
            .count();
        active_count as f64 * self.policy.max_channel_current_ma
    }

    pub fn bank_headroom_ma(&self) -> f64 {
        (self.policy.total_bank_current_budget_ma - self.total_projected_bank_current_ma()).max(0.0)
    }

    pub fn active_phantom_channels(&self) -> BTreeSet<ChannelId> {
        self.channels
            .iter()
            .filter(|(_, ch)| ch.phantom_state.is_energized())
            .map(|(&id, _)| id)
            .collect()
    }

    pub fn faulted_channels(&self) -> BTreeSet<ChannelId> {
        self.channels
            .iter()
            .filter(|(_, ch)| ch.fault_code.is_some())
            .map(|(&id, _)| id)
            .collect()
    }

    pub fn evaluate_channel_advisories(
        &self,
        id: ChannelId,
    ) -> Result<Vec<SafetyAdvisory>, InterlockError> {
        let ch = self
            .channels
            .get(&id)
            .ok_or(InterlockError::ChannelNotFound(id))?;
        let mut advisories = Vec::new();
        if let Some(fault) = ch.fault_code {
            advisories.push(SafetyAdvisory {
                channel: id,
                severity: SafetySeverity::Critical,
                message: format!("通道故障锁定：{}", fault),
                suggested_pad: None,
            });
        }
        if ch.mic_profile.requires_phantom_48v() && ch.phantom_state == PhantomState::Off {
            advisories.push(SafetyAdvisory {
                channel: id,
                severity: SafetySeverity::Info,
                message: "当前话筒通常需要 48V 幻象供电方可正常工作".to_string(),
                suggested_pad: None,
            });
        }
        if ch.phantom_voltage_v > self.policy.unplug_safe_voltage_v
            && ch.phantom_state == PhantomState::RampingDown
        {
            advisories.push(SafetyAdvisory {
                channel: id,
                severity: SafetySeverity::Warning,
                message: format!(
                    "残余电压 {:.2} V，请等待泄放完成再拔插线缆",
                    ch.phantom_voltage_v
                ),
                suggested_pad: None,
            });
        }
        if ch.clip_streak >= self.policy.clip_consecutive_frames
            && ch.pad != PadAttenuation::Pad30Db
        {
            let next_pad = ch.pad.next_stronger();
            advisories.push(SafetyAdvisory {
                channel: id,
                severity: SafetySeverity::Warning,
                message: format!(
                    "检测到连续 {} 帧削波（峰值 {:.1} dBFS），建议切换至 {}",
                    ch.clip_streak,
                    ch.peak_dbfs,
                    next_pad.label_zh()
                ),
                suggested_pad: Some(next_pad),
            });
        }
        if self.bank_headroom_ma() < self.policy.max_channel_current_ma {
            advisories.push(SafetyAdvisory {
                channel: id,
                severity: SafetySeverity::Warning,
                message: "供电组剩余电流预算不足以再开启新通道 48V".to_string(),
                suggested_pad: None,
            });
        }
        Ok(advisories)
    }

    pub fn snapshot(&self) -> SafetySnapshot {
        SafetySnapshot {
            total_channels: self.channels.len(),
            active_phantom_channels: self.active_phantom_channels(),
            faulted_channels: self.faulted_channels(),
            projected_bank_current_ma: self.total_projected_bank_current_ma(),
            bank_headroom_ma: self.bank_headroom_ma(),
            linked_group_count: self.linked_groups.len(),
            event_count: self.events.len(),
        }
    }

    pub fn events(&self) -> &[SafetyEvent] {
        &self.events
    }

    fn projected_bank_current_with_channel(&self, target: ChannelId) -> f64 {
        let mut active_count = self
            .channels
            .values()
            .filter(|ch| ch.phantom_state.is_energized())
            .count();
        if let Some(ch) = self.channels.get(&target) {
            if !ch.phantom_state.is_energized() {
                active_count = active_count.saturating_add(1);
            }
        }
        active_count as f64 * self.policy.max_channel_current_ma
    }

    fn begin_ramp_down(&mut self, id: ChannelId, now_ms: u64) -> u64 {
        let mute_hold_ms = if self.policy.auto_mute_during_transition {
            self.policy.ramp_down_ms
        } else {
            0
        };
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.phantom_state = PhantomState::RampingDown;
            ch.phantom_elapsed_ms = 0;
            if mute_hold_ms > 0 {
                ch.auto_muted_by_interlock = true;
                ch.mute_hold_remaining_ms = ch.mute_hold_remaining_ms.max(mute_hold_ms);
            }
        }
        self.push_event(SafetyEvent::PhantomRampDownStarted {
            channel: id,
            timestamp_ms: now_ms,
        });
        if mute_hold_ms > 0 {
            self.push_event(SafetyEvent::AutoMuteEngaged {
                channel: id,
                timestamp_ms: now_ms,
                hold_ms: mute_hold_ms,
            });
        }
        mute_hold_ms
    }

    fn push_event(&mut self, event: SafetyEvent) {
        if self.events.len() >= self.policy.max_event_log_len {
            let overflow = self.events.len() + 1 - self.policy.max_event_log_len;
            self.events.drain(0..overflow);
        }
        self.events.push(event);
    }
}

#[cfg(test)]
mod tests;
