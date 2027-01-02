use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChannelId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkGroupId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BusId(pub u8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreampGuardError {
    InvalidChannelId(u16),
    ChannelNotFound(ChannelId),
    DuplicateChannelId(ChannelId),
    InvalidLinkGroupId(u16),
    LinkGroupNotFound(LinkGroupId),
    DuplicateLinkGroupId(LinkGroupId),
    BusNotFound(BusId),
    DuplicateBusId(BusId),
    InvalidGainRange(i32, i32),
    GainOutOfRange(ChannelId, i32, i32, i32),
    InvalidStepSize(i32),
    InvalidPadValue(i32),
    InvalidBusSpec(String),
    InvalidLinkGroup(String),
    ChannelAlreadyInLinkGroup(ChannelId, LinkGroupId),
    PhantomBlocked(ChannelId, String),
    InvalidMeterPolicy(String),
    CodecFormatError(String),
    ChecksumMismatch(u64, u64),
    EmptyBank,
}

impl fmt::Display for PreampGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(id) => {
                write!(f, "话放通道编号无效：{}，必须大于 0", id)
            }
            Self::ChannelNotFound(id) => {
                write!(f, "未找到话放通道：{}", id.0)
            }
            Self::DuplicateChannelId(id) => {
                write!(f, "话放通道编号重复：{}", id.0)
            }
            Self::InvalidLinkGroupId(id) => {
                write!(f, "增益联动组编号无效：{}，必须大于 0", id)
            }
            Self::LinkGroupNotFound(id) => {
                write!(f, "未找到增益联动组：{}", id.0)
            }
            Self::DuplicateLinkGroupId(id) => {
                write!(f, "增益联动组编号重复：{}", id.0)
            }
            Self::BusNotFound(id) => {
                write!(f, "未找到幻象电源母线：{}", id.0)
            }
            Self::DuplicateBusId(id) => {
                write!(f, "幻象电源母线编号重复：{}", id.0)
            }
            Self::InvalidGainRange(min_v, max_v) => {
                write!(
                    f,
                    "增益范围无效：最小值 {} 大于或等于最大值 {}",
                    min_v, max_v
                )
            }
            Self::GainOutOfRange(id, val, min_v, max_v) => {
                write!(
                    f,
                    "通道 {} 目标增益 {} 超出硬件范围 [{}, {}]",
                    id.0, val, min_v, max_v
                )
            }
            Self::InvalidStepSize(step) => {
                write!(f, "增益步进值无效：{}，必须大于 0", step)
            }
            Self::InvalidPadValue(pad) => {
                write!(f, "衰减器数值无效：{}，必须大于或等于 0", pad)
            }
            Self::InvalidBusSpec(reason) => {
                write!(f, "幻象电源母线配置无效：{}", reason)
            }
            Self::InvalidLinkGroup(reason) => {
                write!(f, "增益联动组配置无效：{}", reason)
            }
            Self::ChannelAlreadyInLinkGroup(ch, grp) => {
                write!(f, "通道 {} 已属于联动组 {}", ch.0, grp.0)
            }
            Self::PhantomBlocked(ch, reason) => {
                write!(
                    f,
                    "通道 {} 的 48V 幻象电源操作被安全保护拦截：{}",
                    ch.0, reason
                )
            }
            Self::InvalidMeterPolicy(reason) => {
                write!(f, "削波预警策略参数无效：{}", reason)
            }
            Self::CodecFormatError(reason) => {
                write!(f, "快照编解码格式错误：{}", reason)
            }
            Self::ChecksumMismatch(got, want) => {
                write!(f, "快照校验和不匹配：实际 {:016x}，期望 {:016x}", got, want)
            }
            Self::EmptyBank => {
                write!(f, "话放通道库为空，无法执行此操作")
            }
        }
    }
}

impl Error for PreampGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputConnectorKind {
    XlrBalanced,
    ComboXlrTrs,
    TrsLine,
    TsHiZInstrument,
    DigitalAesEbu,
}

impl InputConnectorKind {
    pub fn supports_phantom_power(self) -> bool {
        matches!(self, Self::XlrBalanced | Self::ComboXlrTrs)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::XlrBalanced => "XLR",
            Self::ComboXlrTrs => "COMBO",
            Self::TrsLine => "TRS",
            Self::TsHiZInstrument => "HIZ",
            Self::DigitalAesEbu => "AES",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "XLR" => Ok(Self::XlrBalanced),
            "COMBO" => Ok(Self::ComboXlrTrs),
            "TRS" => Ok(Self::TrsLine),
            "HIZ" => Ok(Self::TsHiZInstrument),
            "AES" => Ok(Self::DigitalAesEbu),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知输入接口类型：{}",
                s
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MicrophoneKind {
    Dynamic,
    Condenser48V,
    ActiveRibbon,
    PassiveRibbon,
    TubeSelfPowered,
    LineLevelSource,
    HiZInstrument,
    UnknownDevice,
}

impl MicrophoneKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Dynamic => "DYNAMIC",
            Self::Condenser48V => "CONDENSER",
            Self::ActiveRibbon => "ACTIVE_RIBBON",
            Self::PassiveRibbon => "PASSIVE_RIBBON",
            Self::TubeSelfPowered => "TUBE",
            Self::LineLevelSource => "LINE",
            Self::HiZInstrument => "HIZ_INST",
            Self::UnknownDevice => "UNKNOWN",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "DYNAMIC" => Ok(Self::Dynamic),
            "CONDENSER" => Ok(Self::Condenser48V),
            "ACTIVE_RIBBON" => Ok(Self::ActiveRibbon),
            "PASSIVE_RIBBON" => Ok(Self::PassiveRibbon),
            "TUBE" => Ok(Self::TubeSelfPowered),
            "LINE" => Ok(Self::LineLevelSource),
            "HIZ_INST" => Ok(Self::HiZInstrument),
            "UNKNOWN" => Ok(Self::UnknownDevice),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知话筒或音源类型：{}",
                s
            ))),
        }
    }

    pub fn requires_phantom_48v(self) -> bool {
        matches!(self, Self::Condenser48V | Self::ActiveRibbon)
    }

    pub fn forbids_phantom_48v(self) -> bool {
        matches!(
            self,
            Self::PassiveRibbon
                | Self::TubeSelfPowered
                | Self::LineLevelSource
                | Self::HiZInstrument
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dynamic => "动圈话筒",
            Self::Condenser48V => "电容话筒",
            Self::ActiveRibbon => "有源铝带话筒",
            Self::PassiveRibbon => "无源铝带话筒",
            Self::TubeSelfPowered => "独立供电电子管话筒",
            Self::LineLevelSource => "线路电平音源",
            Self::HiZInstrument => "高阻乐器输入",
            Self::UnknownDevice => "未识别设备",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhantomState {
    Off,
    RampUp,
    Active48V,
    RampDown,
    FaultTripped,
}

impl PhantomState {
    pub fn is_energized(self) -> bool {
        matches!(self, Self::RampUp | Self::Active48V)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "OFF",
            Self::RampUp => "RAMP_UP",
            Self::Active48V => "ACTIVE_48V",
            Self::RampDown => "RAMP_DOWN",
            Self::FaultTripped => "FAULT",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "OFF" => Ok(Self::Off),
            "RAMP_UP" => Ok(Self::RampUp),
            "ACTIVE_48V" => Ok(Self::Active48V),
            "RAMP_DOWN" => Ok(Self::RampDown),
            "FAULT" => Ok(Self::FaultTripped),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知幻象电源状态：{}",
                s
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhantomFaultKind {
    None,
    OverCurrent,
    UnderVoltage,
    ShortCircuit,
    DcLeakageDetected,
}

impl PhantomFaultKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::OverCurrent => "OVER_CURRENT",
            Self::UnderVoltage => "UNDER_VOLTAGE",
            Self::ShortCircuit => "SHORT_CIRCUIT",
            Self::DcLeakageDetected => "DC_LEAKAGE",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "NONE" => Ok(Self::None),
            "OVER_CURRENT" => Ok(Self::OverCurrent),
            "UNDER_VOLTAGE" => Ok(Self::UnderVoltage),
            "SHORT_CIRCUIT" => Ok(Self::ShortCircuit),
            "DC_LEAKAGE" => Ok(Self::DcLeakageDetected),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知幻象电源故障类型：{}",
                s
            ))),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无故障",
            Self::OverCurrent => "过流保护跳闸",
            Self::UnderVoltage => "母线欠压异常",
            Self::ShortCircuit => "线路短路保护",
            Self::DcLeakageDetected => "检测到直流漏电",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SafetyInterlockState {
    Unlocked,
    SoftLocked,
    HardwareLocked,
}

impl SafetyInterlockState {
    pub fn is_locked(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Unlocked => "UNLOCKED",
            Self::SoftLocked => "SOFT_LOCKED",
            Self::HardwareLocked => "HW_LOCKED",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "UNLOCKED" => Ok(Self::Unlocked),
            "SOFT_LOCKED" => Ok(Self::SoftLocked),
            "HW_LOCKED" => Ok(Self::HardwareLocked),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知安全联锁状态：{}",
                s
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainLinkMode {
    AbsoluteLocked,
    RelativeDelta,
    TrimOnly,
    Unlinked,
}

impl GainLinkMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::AbsoluteLocked => "ABS",
            Self::RelativeDelta => "REL",
            Self::TrimOnly => "TRIM",
            Self::Unlinked => "OFF",
        }
    }

    pub fn from_code(s: &str) -> Result<Self, PreampGuardError> {
        match s {
            "ABS" => Ok(Self::AbsoluteLocked),
            "REL" => Ok(Self::RelativeDelta),
            "TRIM" => Ok(Self::TrimOnly),
            "OFF" => Ok(Self::Unlinked),
            _ => Err(PreampGuardError::CodecFormatError(format!(
                "未知增益联动模式：{}",
                s
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipWarningLevel {
    Safe,
    HeadroomCaution,
    PreClipWarning,
    CriticalNearClip,
    HardClipped,
}

impl ClipWarningLevel {
    pub fn severity_rank(self) -> u8 {
        match self {
            Self::Safe => 0,
            Self::HeadroomCaution => 1,
            Self::PreClipWarning => 2,
            Self::CriticalNearClip => 3,
            Self::HardClipped => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "余量安全",
            Self::HeadroomCaution => "动态余量偏低",
            Self::PreClipWarning => "削波预警",
            Self::CriticalNearClip => "临近削波危险",
            Self::HardClipped => "已发生硬削波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AutoGainAction {
    NoAction,
    SuggestGainUp,
    SuggestTrimDown,
    SuggestPadEngage,
    EmergencyPadAndTrim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhantomGuardVerdict {
    Allowed,
    AllowedWithWarning,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreampHardwareSpec {
    pub min_gain_db_x100: i32,
    pub max_gain_db_x100: i32,
    pub gain_step_db_x100: i32,
    pub pad_attenuation_db_x100: i32,
    pub max_input_level_dbu_x10: i32,
    pub adc_clip_dbfs_x100: i32,
    pub supports_phantom_48v: bool,
    pub phantom_nominal_draw_ma_x10: u32,
    pub connector: InputConnectorKind,
}

impl PreampHardwareSpec {
    pub fn studio_default_xlr() -> Self {
        Self {
            min_gain_db_x100: 0,
            max_gain_db_x100: 7000,
            gain_step_db_x100: 100,
            pad_attenuation_db_x100: 2000,
            max_input_level_dbu_x10: 240,
            adc_clip_dbfs_x100: 0,
            supports_phantom_48v: true,
            phantom_nominal_draw_ma_x10: 70,
            connector: InputConnectorKind::XlrBalanced,
        }
    }

    pub fn validate(&self) -> Result<(), PreampGuardError> {
        if self.min_gain_db_x100 >= self.max_gain_db_x100 {
            return Err(PreampGuardError::InvalidGainRange(
                self.min_gain_db_x100,
                self.max_gain_db_x100,
            ));
        }
        if self.gain_step_db_x100 <= 0 {
            return Err(PreampGuardError::InvalidStepSize(self.gain_step_db_x100));
        }
        if self.pad_attenuation_db_x100 < 0 {
            return Err(PreampGuardError::InvalidPadValue(
                self.pad_attenuation_db_x100,
            ));
        }
        Ok(())
    }

    pub fn quantize_gain(&self, raw_db_x100: i32) -> i32 {
        let clamped = raw_db_x100.clamp(self.min_gain_db_x100, self.max_gain_db_x100);
        let offset = clamped - self.min_gain_db_x100;
        let step = self.gain_step_db_x100;
        let rounded_steps = (offset + step / 2) / step;
        let candidate = self.min_gain_db_x100 + rounded_steps * step;
        candidate.clamp(self.min_gain_db_x100, self.max_gain_db_x100)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhantomBusSpec {
    pub bus_id: BusId,
    pub nominal_voltage_mv: u32,
    pub min_voltage_mv: u32,
    pub max_voltage_mv: u32,
    pub max_current_ma_x10: u32,
    pub active_draw_ma_x10: u32,
    pub fault_latched: bool,
}

impl PhantomBusSpec {
    pub fn iec61938_default(
        bus_id: BusId,
        max_current_ma_x10: u32,
    ) -> Result<Self, PreampGuardError> {
        let bus = Self {
            bus_id,
            nominal_voltage_mv: 48000,
            min_voltage_mv: 44000,
            max_voltage_mv: 52000,
            max_current_ma_x10,
            active_draw_ma_x10: 0,
            fault_latched: false,
        };
        bus.validate()?;
        Ok(bus)
    }

    pub fn validate(&self) -> Result<(), PreampGuardError> {
        if self.min_voltage_mv >= self.max_voltage_mv {
            return Err(PreampGuardError::InvalidBusSpec(
                "母线最低电压必须小于最高电压".to_string(),
            ));
        }
        if self.nominal_voltage_mv < self.min_voltage_mv
            || self.nominal_voltage_mv > self.max_voltage_mv
        {
            return Err(PreampGuardError::InvalidBusSpec(
                "母线标称电压必须处于允许区间内".to_string(),
            ));
        }
        if self.max_current_ma_x10 == 0 {
            return Err(PreampGuardError::InvalidBusSpec(
                "母线最大供电电流必须大于 0".to_string(),
            ));
        }
        Ok(())
    }

    pub fn utilization_bps(&self, projected_draw_ma_x10: u32) -> u32 {
        if self.max_current_ma_x10 == 0 {
            return 10000;
        }
        let numerator = (projected_draw_ma_x10 as u64).saturating_mul(10000);
        let ratio = numerator / (self.max_current_ma_x10 as u64);
        ratio.min(u32::MAX as u64) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMeters {
    pub peak_dbfs_x100: i32,
    pub true_peak_dbfs_x100: i32,
    pub rms_dbfs_x100: i32,
    pub held_peak_dbfs_x100: i32,
    pub hold_remaining_ms: u32,
    pub consecutive_clip_samples: u32,
    pub dc_offset_ppm: i32,
    pub noise_floor_dbfs_x100: i32,
}

impl Default for ChannelMeters {
    fn default() -> Self {
        Self {
            peak_dbfs_x100: -12000,
            true_peak_dbfs_x100: -12000,
            rms_dbfs_x100: -12000,
            held_peak_dbfs_x100: -12000,
            hold_remaining_ms: 0,
            consecutive_clip_samples: 0,
            dc_offset_ppm: 0,
            noise_floor_dbfs_x100: -11000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreampChannel {
    pub id: ChannelId,
    pub label: String,
    pub bus_id: BusId,
    pub spec: PreampHardwareSpec,
    pub mic_kind: MicrophoneKind,
    pub gain_db_x100: i32,
    pub trim_db_x100: i32,
    pub pad_engaged: bool,
    pub hpf_enabled: bool,
    pub hpf_freq_hz: u16,
    pub phase_inverted: bool,
    pub muted: bool,
    pub phantom_state: PhantomState,
    pub phantom_fault: PhantomFaultKind,
    pub operator_confirmed_phantom: bool,
    pub phantom_current_ma_x10: u32,
    pub interlock: SafetyInterlockState,
    pub link_group_id: Option<LinkGroupId>,
    pub meters: ChannelMeters,
    pub last_updated_ms: u64,
}

impl PreampChannel {
    pub fn effective_gain_db_x100(&self) -> i32 {
        let pad_loss = if self.pad_engaged {
            self.spec.pad_attenuation_db_x100
        } else {
            0
        };
        self.gain_db_x100
            .saturating_add(self.trim_db_x100)
            .saturating_sub(pad_loss)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhantomSafetyPolicy {
    pub require_mute_before_toggle: bool,
    pub require_confirm_for_unknown_device: bool,
    pub warn_for_dynamic_mic: bool,
    pub max_dc_leakage_ppm: i32,
    pub max_bus_utilization_bps: u32,
    pub ramp_time_ms: u32,
}

impl Default for PhantomSafetyPolicy {
    fn default() -> Self {
        Self {
            require_mute_before_toggle: true,
            require_confirm_for_unknown_device: true,
            warn_for_dynamic_mic: true,
            max_dc_leakage_ppm: 500,
            max_bus_utilization_bps: 9000,
            ramp_time_ms: 80,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhantomTransitionRequest {
    pub channel_id: ChannelId,
    pub enable_48v: bool,
    pub operator_confirmed: bool,
    pub force_emergency_off: bool,
    pub measured_voltage_mv: u32,
    pub estimated_draw_ma_x10: u32,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhantomGuardDecision {
    pub verdict: PhantomGuardVerdict,
    pub reasons: Vec<String>,
    pub required_actions: Vec<String>,
    pub projected_bus_current_ma_x10: u32,
    pub projected_bus_utilization_bps: u32,
}

pub fn evaluate_phantom_guard(
    channel: &PreampChannel,
    bus: &PhantomBusSpec,
    policy: &PhantomSafetyPolicy,
    request: &PhantomTransitionRequest,
) -> PhantomGuardDecision {
    let mut reasons = Vec::new();
    let mut required_actions = Vec::new();
    let mut blocked = false;
    let mut warning = false;

    let current_draw = if channel.phantom_state.is_energized() {
        channel.phantom_current_ma_x10
    } else {
        0
    };
    let target_draw = if request.enable_48v {
        if request.estimated_draw_ma_x10 > 0 {
            request.estimated_draw_ma_x10
        } else {
            channel.spec.phantom_nominal_draw_ma_x10
        }
    } else {
        0
    };
    let projected_bus_current = bus
        .active_draw_ma_x10
        .saturating_sub(current_draw)
        .saturating_add(target_draw);
    let projected_util_bps = bus.utilization_bps(projected_bus_current);

    if !request.enable_48v && request.force_emergency_off {
        reasons.push("执行紧急断电流程，跳过普通联锁前置条件".to_string());
        return PhantomGuardDecision {
            verdict: PhantomGuardVerdict::Allowed,
            reasons,
            required_actions,
            projected_bus_current_ma_x10: projected_bus_current,
            projected_bus_utilization_bps: projected_util_bps,
        };
    }

    if channel.interlock.is_locked() {
        blocked = true;
        let lock_text = match channel.interlock {
            SafetyInterlockState::SoftLocked => "通道处于软件安全锁定状态",
            SafetyInterlockState::HardwareLocked => "通道处于硬件物理锁定状态",
            SafetyInterlockState::Unlocked => "",
        };
        reasons.push(lock_text.to_string());
        required_actions.push("先解除通道安全联锁后再切换幻象电源".to_string());
    }

    if policy.require_mute_before_toggle && !channel.muted {
        blocked = true;
        reasons.push("切换 48V 幻象电源前通道未静音，存在爆音损伤监听风险".to_string());
        required_actions.push("请先将对应通道静音后重试".to_string());
    }

    if !request.enable_48v {
        if !channel.phantom_state.is_energized()
            && channel.phantom_state != PhantomState::FaultTripped
        {
            warning = true;
            reasons.push("通道幻象电源已处于关闭状态".to_string());
        }
        let verdict = if blocked {
            PhantomGuardVerdict::Blocked
        } else if warning {
            PhantomGuardVerdict::AllowedWithWarning
        } else {
            PhantomGuardVerdict::Allowed
        };
        return PhantomGuardDecision {
            verdict,
            reasons,
            required_actions,
            projected_bus_current_ma_x10: projected_bus_current,
            projected_bus_utilization_bps: projected_util_bps,
        };
    }

    if bus.fault_latched || channel.phantom_fault != PhantomFaultKind::None {
        blocked = true;
        reasons.push(format!(
            "母线或通道存在未清除故障锁存：{}",
            channel.phantom_fault.label_zh()
        ));
        required_actions.push("排查线路故障并显式执行故障复位".to_string());
    }

    if !channel.spec.supports_phantom_48v || !channel.spec.connector.supports_phantom_power() {
        blocked = true;
        reasons.push(format!(
            "当前输入接口 {} 不支持 48V 幻象电源",
            channel.spec.connector.code()
        ));
        required_actions.push("请切换至平衡 XLR 或 Combo 话筒接口".to_string());
    }

    if channel.mic_kind.forbids_phantom_48v() {
        blocked = true;
        reasons.push(format!(
            "当前设备类型为{}，严禁施加 48V 幻象电源",
            channel.mic_kind.label_zh()
        ));
        required_actions.push("立即保持 48V 关闭，防止烧毁话筒或前级输入".to_string());
    }

    if channel.mic_kind == MicrophoneKind::UnknownDevice
        && policy.require_confirm_for_unknown_device
        && !request.operator_confirmed
        && !channel.operator_confirmed_phantom
    {
        blocked = true;
        reasons.push("接入设备类型未识别，需操作员人工确认支持 48V 后方可开启".to_string());
        required_actions.push("核实设备规格并传入人工确认标记".to_string());
    }

    if channel.mic_kind == MicrophoneKind::Dynamic && policy.warn_for_dynamic_mic {
        warning = true;
        reasons.push("动圈话筒通常无需 48V 幻象电源，仅建议在特殊需求下开启".to_string());
    }

    if request.measured_voltage_mv > 0
        && (request.measured_voltage_mv < bus.min_voltage_mv
            || request.measured_voltage_mv > bus.max_voltage_mv)
    {
        blocked = true;
        reasons.push(format!(
            "母线实测电压 {} mV 超出允许范围 [{}, {}] mV",
            request.measured_voltage_mv, bus.min_voltage_mv, bus.max_voltage_mv
        ));
        required_actions.push("检查外部电源适配器与母线稳压模块".to_string());
    }

    if projected_bus_current > bus.max_current_ma_x10 {
        blocked = true;
        reasons.push(format!(
            "开启后母线总电流 {} (0.1mA) 超出硬件上限 {} (0.1mA)",
            projected_bus_current, bus.max_current_ma_x10
        ));
        required_actions.push("关闭同母线闲置通道的 48V 或迁移至其他母线".to_string());
    } else if projected_util_bps > policy.max_bus_utilization_bps {
        warning = true;
        reasons.push(format!(
            "开启后母线电流负载率达到 {} bps，超过安全预警阈值 {} bps",
            projected_util_bps, policy.max_bus_utilization_bps
        ));
    }

    if channel.meters.dc_offset_ppm.abs() > policy.max_dc_leakage_ppm {
        blocked = true;
        reasons.push(format!(
            "检测到输入端异常直流偏移 {} ppm，超出漏电保护上限 {} ppm",
            channel.meters.dc_offset_ppm.abs(),
            policy.max_dc_leakage_ppm
        ));
        required_actions.push("断开线缆并检查电容耦合及接插件状态".to_string());
    }

    let verdict = if blocked {
        PhantomGuardVerdict::Blocked
    } else if warning {
        PhantomGuardVerdict::AllowedWithWarning
    } else {
        PhantomGuardVerdict::Allowed
    };

    PhantomGuardDecision {
        verdict,
        reasons,
        required_actions,
        projected_bus_current_ma_x10: projected_bus_current,
        projected_bus_utilization_bps: projected_util_bps,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GainLinkGroup {
    pub group_id: LinkGroupId,
    pub name: String,
    pub mode: GainLinkMode,
    pub primary_channel: ChannelId,
    pub members: BTreeSet<ChannelId>,
    pub member_offsets_db_x100: BTreeMap<ChannelId, i32>,
    pub link_pad: bool,
    pub link_phantom: bool,
    pub link_phase: bool,
    pub link_hpf: bool,
    pub link_mute: bool,
    pub clamp_preserving_relative_span: bool,
}

impl GainLinkGroup {
    pub fn validate(&self) -> Result<(), PreampGuardError> {
        if self.group_id.0 == 0 {
            return Err(PreampGuardError::InvalidLinkGroupId(0));
        }
        if self.name.trim().is_empty() {
            return Err(PreampGuardError::InvalidLinkGroup(
                "联动组名称不能为空".to_string(),
            ));
        }
        if self.members.len() < 2 {
            return Err(PreampGuardError::InvalidLinkGroup(
                "联动组至少需要包含 2 个通道".to_string(),
            ));
        }
        if !self.members.contains(&self.primary_channel) {
            return Err(PreampGuardError::InvalidLinkGroup(
                "主控通道必须位于联动组成员列表中".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GainRampStep {
    pub step_index: u16,
    pub gain_db_x100: i32,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedGainPlan {
    pub group_id: LinkGroupId,
    pub requested_primary_gain_db_x100: i32,
    pub effective_delta_db_x100: i32,
    pub clamped_by_limit: bool,
    pub limiting_channel: Option<ChannelId>,
    pub channel_targets_db_x100: BTreeMap<ChannelId, i32>,
}

pub fn build_gain_ramp_plan(
    from_db_x100: i32,
    to_db_x100: i32,
    max_step_db_x100: i32,
    step_interval_ms: u32,
) -> Result<Vec<GainRampStep>, PreampGuardError> {
    if max_step_db_x100 <= 0 {
        return Err(PreampGuardError::InvalidStepSize(max_step_db_x100));
    }
    let delta = to_db_x100 - from_db_x100;
    if delta == 0 {
        return Ok(vec![GainRampStep {
            step_index: 0,
            gain_db_x100: to_db_x100,
            duration_ms: 0,
        }]);
    }
    let steps_count =
        ((delta.unsigned_abs() + max_step_db_x100 as u32 - 1) / max_step_db_x100 as u32) as usize;
    let mut plan = Vec::with_capacity(steps_count);
    for idx in 1..=steps_count {
        let next_gain = if idx == steps_count {
            to_db_x100
        } else {
            let signed_step = if delta > 0 {
                max_step_db_x100
            } else {
                -max_step_db_x100
            };
            from_db_x100 + signed_step * idx as i32
        };
        plan.push(GainRampStep {
            step_index: (idx - 1) as u16,
            gain_db_x100: next_gain,
            duration_ms: step_interval_ms,
        });
    }
    Ok(plan)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipWarningPolicy {
    pub caution_dbfs_x100: i32,
    pub warning_dbfs_x100: i32,
    pub critical_dbfs_x100: i32,
    pub clip_dbfs_x100: i32,
    pub min_clip_samples_for_latch: u32,
    pub target_headroom_dbfs_x100: i32,
    pub auto_pad_threshold_db_x100: i32,
    pub peak_hold_ms: u32,
    pub peak_fall_db_per_sec_x100: i32,
}

impl Default for ClipWarningPolicy {
    fn default() -> Self {
        Self {
            caution_dbfs_x100: -1200,
            warning_dbfs_x100: -600,
            critical_dbfs_x100: -150,
            clip_dbfs_x100: -10,
            min_clip_samples_for_latch: 3,
            target_headroom_dbfs_x100: -1200,
            auto_pad_threshold_db_x100: -1400,
            peak_hold_ms: 1500,
            peak_fall_db_per_sec_x100: 1200,
        }
    }
}

impl ClipWarningPolicy {
    pub fn validate(&self) -> Result<(), PreampGuardError> {
        if !(self.caution_dbfs_x100 < self.warning_dbfs_x100
            && self.warning_dbfs_x100 < self.critical_dbfs_x100
            && self.critical_dbfs_x100 < self.clip_dbfs_x100)
        {
            return Err(PreampGuardError::InvalidMeterPolicy(
                "预警阈值必须严格满足 caution < warning < critical < clip".to_string(),
            ));
        }
        if self.min_clip_samples_for_latch == 0 {
            return Err(PreampGuardError::InvalidMeterPolicy(
                "削波锁存采样点阈值必须大于 0".to_string(),
            ));
        }
        if self.peak_fall_db_per_sec_x100 <= 0 {
            return Err(PreampGuardError::InvalidMeterPolicy(
                "峰值回落速率必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipWarningReport {
    pub channel_id: ChannelId,
    pub level: ClipWarningLevel,
    pub observed_peak_dbfs_x100: i32,
    pub margin_to_clip_db_x100: i32,
    pub suggested_action: AutoGainAction,
    pub recommended_gain_delta_db_x100: i32,
    pub recommended_pad: bool,
    pub explanation: String,
}

pub fn evaluate_channel_clip_warning(
    channel: &PreampChannel,
    policy: &ClipWarningPolicy,
) -> ClipWarningReport {
    let observed_peak = channel
        .meters
        .peak_dbfs_x100
        .max(channel.meters.true_peak_dbfs_x100);
    let margin = policy.clip_dbfs_x100 - observed_peak;

    let latched_clip = observed_peak >= policy.clip_dbfs_x100
        && channel.meters.consecutive_clip_samples >= policy.min_clip_samples_for_latch;

    let level = if latched_clip {
        ClipWarningLevel::HardClipped
    } else if observed_peak >= policy.critical_dbfs_x100 {
        ClipWarningLevel::CriticalNearClip
    } else if observed_peak >= policy.warning_dbfs_x100 {
        ClipWarningLevel::PreClipWarning
    } else if observed_peak >= policy.caution_dbfs_x100 {
        ClipWarningLevel::HeadroomCaution
    } else {
        ClipWarningLevel::Safe
    };

    let (suggested_action, recommended_delta, recommended_pad, explanation) = match level {
        ClipWarningLevel::HardClipped => {
            let over = observed_peak - policy.target_headroom_dbfs_x100;
            if !channel.pad_engaged && over >= policy.auto_pad_threshold_db_x100.abs() {
                let residual = over - channel.spec.pad_attenuation_db_x100;
                let trim_delta = if residual > 0 { -residual } else { 0 };
                (
                    AutoGainAction::EmergencyPadAndTrim,
                    trim_delta,
                    true,
                    "检测到连续硬削波，建议立即启用 Pad 衰减并下调增益以恢复安全余量".to_string(),
                )
            } else {
                (
                    AutoGainAction::SuggestTrimDown,
                    -over,
                    channel.pad_engaged,
                    "检测到连续硬削波，建议下调话放增益以恢复目标余量".to_string(),
                )
            }
        }
        ClipWarningLevel::CriticalNearClip => {
            let delta = policy.target_headroom_dbfs_x100 - observed_peak;
            let need_pad =
                !channel.pad_engaged && channel.gain_db_x100 <= channel.spec.min_gain_db_x100 + 300;
            if need_pad {
                (
                    AutoGainAction::SuggestPadEngage,
                    0,
                    true,
                    "信号临近削波且当前增益已接近下限，建议启用硬件 Pad 衰减".to_string(),
                )
            } else {
                (
                    AutoGainAction::SuggestTrimDown,
                    delta,
                    channel.pad_engaged,
                    "信号临近削波阈值，建议立即降低增益留出瞬态余量".to_string(),
                )
            }
        }
        ClipWarningLevel::PreClipWarning => {
            let delta = policy.target_headroom_dbfs_x100 - observed_peak;
            (
                AutoGainAction::SuggestTrimDown,
                delta,
                channel.pad_engaged,
                "信号进入削波预警区，建议适度降低增益防止大动态爆音".to_string(),
            )
        }
        ClipWarningLevel::HeadroomCaution => (
            AutoGainAction::NoAction,
            0,
            channel.pad_engaged,
            "动态余量偏低但暂未接近削波，保持持续监测".to_string(),
        ),
        ClipWarningLevel::Safe => {
            if observed_peak < -3600 && channel.gain_db_x100 + 600 <= channel.spec.max_gain_db_x100
            {
                let delta = (policy.target_headroom_dbfs_x100 - observed_peak).min(1200);
                (
                    AutoGainAction::SuggestGainUp,
                    delta,
                    channel.pad_engaged,
                    "信号电平偏低，可在保证底噪可控前提下适当提升增益".to_string(),
                )
            } else {
                (
                    AutoGainAction::NoAction,
                    0,
                    channel.pad_engaged,
                    "当前电平余量处于安全区间".to_string(),
                )
            }
        }
    };

    ClipWarningReport {
        channel_id: channel.id,
        level,
        observed_peak_dbfs_x100: observed_peak,
        margin_to_clip_db_x100: margin,
        suggested_action,
        recommended_gain_delta_db_x100: recommended_delta,
        recommended_pad,
        explanation,
    }
}

pub fn update_meter_ballistics(
    meters: &mut ChannelMeters,
    sample_peak_dbfs_x100: i32,
    sample_true_peak_dbfs_x100: i32,
    sample_rms_dbfs_x100: i32,
    elapsed_ms: u32,
    policy: &ClipWarningPolicy,
) {
    meters.peak_dbfs_x100 = sample_peak_dbfs_x100;
    meters.true_peak_dbfs_x100 = sample_true_peak_dbfs_x100;
    meters.rms_dbfs_x100 = sample_rms_dbfs_x100;

    let max_now = sample_peak_dbfs_x100.max(sample_true_peak_dbfs_x100);
    if max_now >= policy.clip_dbfs_x100 {
        meters.consecutive_clip_samples = meters.consecutive_clip_samples.saturating_add(1);
    } else {
        meters.consecutive_clip_samples = 0;
    }

    if max_now >= meters.held_peak_dbfs_x100 {
        meters.held_peak_dbfs_x100 = max_now;
        meters.hold_remaining_ms = policy.peak_hold_ms;
    } else if meters.hold_remaining_ms > elapsed_ms {
        meters.hold_remaining_ms -= elapsed_ms;
    } else {
        let decay_ms = elapsed_ms.saturating_sub(meters.hold_remaining_ms);
        meters.hold_remaining_ms = 0;
        let decay_db_x100 =
            ((policy.peak_fall_db_per_sec_x100 as u64 * decay_ms as u64) / 1000) as i32;
        let decayed = meters.held_peak_dbfs_x100.saturating_sub(decay_db_x100);
        meters.held_peak_dbfs_x100 = decayed.max(max_now);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreampAuditEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub channel_id: Option<ChannelId>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankHealthSummary {
    pub total_channels: usize,
    pub phantom_active_count: usize,
    pub fault_tripped_count: usize,
    pub linked_group_count: usize,
    pub clipped_channel_count: usize,
    pub warning_channel_count: usize,
    pub worst_margin_db_x100: i32,
    pub max_bus_utilization_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreampBank {
    pub buses: BTreeMap<BusId, PhantomBusSpec>,
    pub channels: BTreeMap<ChannelId, PreampChannel>,
    pub link_groups: BTreeMap<LinkGroupId, GainLinkGroup>,
    pub phantom_policy: PhantomSafetyPolicy,
    pub clip_policy: ClipWarningPolicy,
    pub audit_log: Vec<PreampAuditEvent>,
    next_seq: u64,
}

impl Default for PreampBank {
    fn default() -> Self {
        Self::new()
    }
}

impl PreampBank {
    pub fn new() -> Self {
        Self {
            buses: BTreeMap::new(),
            channels: BTreeMap::new(),
            link_groups: BTreeMap::new(),
            phantom_policy: PhantomSafetyPolicy::default(),
            clip_policy: ClipWarningPolicy::default(),
            audit_log: Vec::new(),
            next_seq: 1,
        }
    }

    fn record_audit(&mut self, timestamp_ms: u64, channel_id: Option<ChannelId>, summary: String) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(PreampAuditEvent {
            seq,
            timestamp_ms,
            channel_id,
            summary,
        });
    }

    pub fn add_bus(&mut self, bus: PhantomBusSpec) -> Result<(), PreampGuardError> {
        bus.validate()?;
        if self.buses.contains_key(&bus.bus_id) {
            return Err(PreampGuardError::DuplicateBusId(bus.bus_id));
        }
        let id = bus.bus_id;
        self.buses.insert(id, bus);
        self.record_audit(0, None, format!("注册幻象电源母线 {}", id.0));
        Ok(())
    }

    pub fn add_channel(&mut self, mut channel: PreampChannel) -> Result<(), PreampGuardError> {
        if channel.id.0 == 0 {
            return Err(PreampGuardError::InvalidChannelId(0));
        }
        channel.spec.validate()?;
        if !self.buses.contains_key(&channel.bus_id) {
            return Err(PreampGuardError::BusNotFound(channel.bus_id));
        }
        if self.channels.contains_key(&channel.id) {
            return Err(PreampGuardError::DuplicateChannelId(channel.id));
        }
        channel.gain_db_x100 = channel.spec.quantize_gain(channel.gain_db_x100);
        let ch_id = channel.id;
        self.channels.insert(ch_id, channel);
        self.record_audit(0, Some(ch_id), format!("注册话放通道 {}", ch_id.0));
        Ok(())
    }

    pub fn create_link_group(&mut self, group: GainLinkGroup) -> Result<(), PreampGuardError> {
        group.validate()?;
        if self.link_groups.contains_key(&group.group_id) {
            return Err(PreampGuardError::DuplicateLinkGroupId(group.group_id));
        }
        for &ch_id in &group.members {
            let ch = self
                .channels
                .get(&ch_id)
                .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
            if let Some(existing) = ch.link_group_id {
                return Err(PreampGuardError::ChannelAlreadyInLinkGroup(ch_id, existing));
            }
        }
        let gid = group.group_id;
        let members: Vec<ChannelId> = group.members.iter().copied().collect();
        self.link_groups.insert(gid, group);
        for ch_id in members {
            if let Some(ch) = self.channels.get_mut(&ch_id) {
                ch.link_group_id = Some(gid);
            }
        }
        self.record_audit(0, None, format!("创建增益联动组 {}", gid.0));
        Ok(())
    }

    pub fn plan_linked_gain(
        &self,
        group_id: LinkGroupId,
        target_primary_gain_db_x100: i32,
    ) -> Result<LinkedGainPlan, PreampGuardError> {
        let group = self
            .link_groups
            .get(&group_id)
            .ok_or(PreampGuardError::LinkGroupNotFound(group_id))?;
        let primary = self
            .channels
            .get(&group.primary_channel)
            .ok_or(PreampGuardError::ChannelNotFound(group.primary_channel))?;
        let requested_delta = target_primary_gain_db_x100 - primary.gain_db_x100;

        let mut targets = BTreeMap::new();
        let mut clamped_by_limit = false;
        let mut limiting_channel = None;

        match group.mode {
            GainLinkMode::Unlinked => {
                let q = primary.spec.quantize_gain(target_primary_gain_db_x100);
                if q != target_primary_gain_db_x100 {
                    clamped_by_limit = true;
                    limiting_channel = Some(primary.id);
                }
                targets.insert(primary.id, q);
                return Ok(LinkedGainPlan {
                    group_id,
                    requested_primary_gain_db_x100: target_primary_gain_db_x100,
                    effective_delta_db_x100: q - primary.gain_db_x100,
                    clamped_by_limit,
                    limiting_channel,
                    channel_targets_db_x100: targets,
                });
            }
            GainLinkMode::TrimOnly => {
                for &ch_id in &group.members {
                    let ch = self
                        .channels
                        .get(&ch_id)
                        .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
                    targets.insert(ch_id, ch.gain_db_x100);
                }
                return Ok(LinkedGainPlan {
                    group_id,
                    requested_primary_gain_db_x100: target_primary_gain_db_x100,
                    effective_delta_db_x100: 0,
                    clamped_by_limit: false,
                    limiting_channel: None,
                    channel_targets_db_x100: targets,
                });
            }
            GainLinkMode::AbsoluteLocked => {
                let mut target = target_primary_gain_db_x100;
                if group.clamp_preserving_relative_span {
                    for &ch_id in &group.members {
                        let ch = self
                            .channels
                            .get(&ch_id)
                            .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
                        let offset = group
                            .member_offsets_db_x100
                            .get(&ch_id)
                            .copied()
                            .unwrap_or(0);
                        let raw = target + offset;
                        let clamped = raw.clamp(ch.spec.min_gain_db_x100, ch.spec.max_gain_db_x100);
                        if clamped != raw {
                            target -= raw - clamped;
                            clamped_by_limit = true;
                            limiting_channel = Some(ch_id);
                        }
                    }
                }
                for &ch_id in &group.members {
                    let ch = self
                        .channels
                        .get(&ch_id)
                        .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
                    let offset = group
                        .member_offsets_db_x100
                        .get(&ch_id)
                        .copied()
                        .unwrap_or(0);
                    let q = ch.spec.quantize_gain(target + offset);
                    targets.insert(ch_id, q);
                }
                return Ok(LinkedGainPlan {
                    group_id,
                    requested_primary_gain_db_x100: target_primary_gain_db_x100,
                    effective_delta_db_x100: target - primary.gain_db_x100,
                    clamped_by_limit,
                    limiting_channel,
                    channel_targets_db_x100: targets,
                });
            }
            GainLinkMode::RelativeDelta => {
                let mut effective_delta = requested_delta;
                if group.clamp_preserving_relative_span {
                    for &ch_id in &group.members {
                        let ch = self
                            .channels
                            .get(&ch_id)
                            .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
                        let raw = ch.gain_db_x100 + effective_delta;
                        let clamped = raw.clamp(ch.spec.min_gain_db_x100, ch.spec.max_gain_db_x100);
                        if clamped != raw {
                            effective_delta = clamped - ch.gain_db_x100;
                            clamped_by_limit = true;
                            limiting_channel = Some(ch_id);
                        }
                    }
                }
                for &ch_id in &group.members {
                    let ch = self
                        .channels
                        .get(&ch_id)
                        .ok_or(PreampGuardError::ChannelNotFound(ch_id))?;
                    let q = ch.spec.quantize_gain(ch.gain_db_x100 + effective_delta);
                    targets.insert(ch_id, q);
                }
                return Ok(LinkedGainPlan {
                    group_id,
                    requested_primary_gain_db_x100: target_primary_gain_db_x100,
                    effective_delta_db_x100: effective_delta,
                    clamped_by_limit,
                    limiting_channel,
                    channel_targets_db_x100: targets,
                });
            }
        }
    }

    pub fn apply_channel_gain(
        &mut self,
        channel_id: ChannelId,
        target_gain_db_x100: i32,
        timestamp_ms: u64,
    ) -> Result<BTreeMap<ChannelId, i32>, PreampGuardError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(PreampGuardError::ChannelNotFound(channel_id))?;
        let link_gid = ch.link_group_id;

        if let Some(gid) = link_gid {
            let group_mode = self
                .link_groups
                .get(&gid)
                .map(|g| g.mode)
                .unwrap_or(GainLinkMode::Unlinked);
            if group_mode != GainLinkMode::Unlinked && group_mode != GainLinkMode::TrimOnly {
                let delta = target_gain_db_x100 - ch.gain_db_x100;
                let primary_id = self
                    .link_groups
                    .get(&gid)
                    .map(|g| g.primary_channel)
                    .unwrap_or(channel_id);
                let primary_gain = self
                    .channels
                    .get(&primary_id)
                    .map(|c| c.gain_db_x100)
                    .unwrap_or(target_gain_db_x100);
                let plan = self.plan_linked_gain(gid, primary_gain + delta)?;
                for (&member_id, &new_gain) in &plan.channel_targets_db_x100 {
                    if let Some(m) = self.channels.get_mut(&member_id) {
                        m.gain_db_x100 = new_gain;
                        m.last_updated_ms = timestamp_ms;
                    }
                }
                self.record_audit(
                    timestamp_ms,
                    Some(channel_id),
                    format!(
                        "联动组 {} 增益调整，有效步长 {} (0.01dB)",
                        gid.0, plan.effective_delta_db_x100
                    ),
                );
                return Ok(plan.channel_targets_db_x100);
            }
        }

        let mut updated = BTreeMap::new();
        let ch_mut = self
            .channels
            .get_mut(&channel_id)
            .ok_or(PreampGuardError::ChannelNotFound(channel_id))?;
        if target_gain_db_x100 < ch_mut.spec.min_gain_db_x100
            || target_gain_db_x100 > ch_mut.spec.max_gain_db_x100
        {
            return Err(PreampGuardError::GainOutOfRange(
                channel_id,
                target_gain_db_x100,
                ch_mut.spec.min_gain_db_x100,
                ch_mut.spec.max_gain_db_x100,
            ));
        }
        let q = ch_mut.spec.quantize_gain(target_gain_db_x100);
        ch_mut.gain_db_x100 = q;
        ch_mut.last_updated_ms = timestamp_ms;
        updated.insert(channel_id, q);
        self.record_audit(
            timestamp_ms,
            Some(channel_id),
            format!("通道 {} 增益设置为 {} (0.01dB)", channel_id.0, q),
        );
        Ok(updated)
    }

    pub fn transition_phantom(
        &mut self,
        request: &PhantomTransitionRequest,
    ) -> Result<PhantomGuardDecision, PreampGuardError> {
        let ch = self
            .channels
            .get(&request.channel_id)
            .ok_or(PreampGuardError::ChannelNotFound(request.channel_id))?;
        let bus = self
            .buses
            .get(&ch.bus_id)
            .ok_or(PreampGuardError::BusNotFound(ch.bus_id))?;
        let decision = evaluate_phantom_guard(ch, bus, &self.phantom_policy, request);

        if decision.verdict == PhantomGuardVerdict::Blocked {
            let reason = decision.reasons.join("；");
            self.record_audit(
                request.timestamp_ms,
                Some(request.channel_id),
                format!("拦截 48V 幻象电源切换：{}", reason),
            );
            return Err(PreampGuardError::PhantomBlocked(request.channel_id, reason));
        }

        let bus_id = ch.bus_id;
        let new_draw = if request.enable_48v {
            if request.estimated_draw_ma_x10 > 0 {
                request.estimated_draw_ma_x10
            } else {
                ch.spec.phantom_nominal_draw_ma_x10
            }
        } else {
            0
        };

        if let Some(ch_mut) = self.channels.get_mut(&request.channel_id) {
            if request.enable_48v {
                ch_mut.phantom_state = PhantomState::Active48V;
                ch_mut.phantom_current_ma_x10 = new_draw;
                if request.operator_confirmed {
                    ch_mut.operator_confirmed_phantom = true;
                }
            } else {
                ch_mut.phantom_state = PhantomState::Off;
                ch_mut.phantom_current_ma_x10 = 0;
            }
            ch_mut.last_updated_ms = request.timestamp_ms;
        }

        if let Some(bus_mut) = self.buses.get_mut(&bus_id) {
            bus_mut.active_draw_ma_x10 = decision.projected_bus_current_ma_x10;
        }

        let action_text = if request.enable_48v {
            "开启"
        } else {
            "关闭"
        };
        self.record_audit(
            request.timestamp_ms,
            Some(request.channel_id),
            format!(
                "通道 {} 已{} 48V 幻象电源",
                request.channel_id.0, action_text
            ),
        );
        Ok(decision)
    }

    pub fn update_microphone_kind(
        &mut self,
        channel_id: ChannelId,
        new_kind: MicrophoneKind,
        timestamp_ms: u64,
    ) -> Result<bool, PreampGuardError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(PreampGuardError::ChannelNotFound(channel_id))?;
        let bus_id = ch.bus_id;
        let old_draw = ch.phantom_current_ma_x10;
        let was_energized = ch.phantom_state.is_energized();
        let mut emergency_shutoff = false;

        if let Some(ch_mut) = self.channels.get_mut(&channel_id) {
            ch_mut.mic_kind = new_kind;
            ch_mut.operator_confirmed_phantom = false;
            ch_mut.last_updated_ms = timestamp_ms;
            if was_energized && new_kind.forbids_phantom_48v() {
                ch_mut.phantom_state = PhantomState::Off;
                ch_mut.phantom_current_ma_x10 = 0;
                emergency_shutoff = true;
            }
        }

        if emergency_shutoff {
            if let Some(bus_mut) = self.buses.get_mut(&bus_id) {
                bus_mut.active_draw_ma_x10 = bus_mut.active_draw_ma_x10.saturating_sub(old_draw);
            }
            self.record_audit(
                timestamp_ms,
                Some(channel_id),
                format!(
                    "检测到通道 {} 更换为{}，已触发 48V 紧急断电保护",
                    channel_id.0,
                    new_kind.label_zh()
                ),
            );
        }

        Ok(emergency_shutoff)
    }

    pub fn trigger_phantom_fault(
        &mut self,
        channel_id: ChannelId,
        fault: PhantomFaultKind,
        latch_bus: bool,
        timestamp_ms: u64,
    ) -> Result<(), PreampGuardError> {
        let ch = self
            .channels
            .get(&channel_id)
            .ok_or(PreampGuardError::ChannelNotFound(channel_id))?;
        let bus_id = ch.bus_id;
        let old_draw = ch.phantom_current_ma_x10;

        if let Some(ch_mut) = self.channels.get_mut(&channel_id) {
            ch_mut.phantom_state = PhantomState::FaultTripped;
            ch_mut.phantom_fault = fault;
            ch_mut.phantom_current_ma_x10 = 0;
            ch_mut.last_updated_ms = timestamp_ms;
        }
        if let Some(bus_mut) = self.buses.get_mut(&bus_id) {
            bus_mut.active_draw_ma_x10 = bus_mut.active_draw_ma_x10.saturating_sub(old_draw);
            if latch_bus {
                bus_mut.fault_latched = true;
            }
        }
        self.record_audit(
            timestamp_ms,
            Some(channel_id),
            format!(
                "通道 {} 触发 48V 故障跳闸：{}",
                channel_id.0,
                fault.label_zh()
            ),
        );
        Ok(())
    }

    pub fn evaluate_all_clip_warnings(&self) -> Vec<ClipWarningReport> {
        self.channels
            .values()
            .map(|ch| evaluate_channel_clip_warning(ch, &self.clip_policy))
            .collect()
    }

    pub fn health_summary(&self) -> BankHealthSummary {
        let mut phantom_active_count = 0usize;
        let mut fault_tripped_count = 0usize;
        let mut clipped_channel_count = 0usize;
        let mut warning_channel_count = 0usize;
        let mut worst_margin_db_x100 = i32::MAX;

        for ch in self.channels.values() {
            if ch.phantom_state.is_energized() {
                phantom_active_count += 1;
            }
            if ch.phantom_state == PhantomState::FaultTripped {
                fault_tripped_count += 1;
            }
            let report = evaluate_channel_clip_warning(ch, &self.clip_policy);
            if report.margin_to_clip_db_x100 < worst_margin_db_x100 {
                worst_margin_db_x100 = report.margin_to_clip_db_x100;
            }
            match report.level {
                ClipWarningLevel::HardClipped => clipped_channel_count += 1,
                ClipWarningLevel::CriticalNearClip | ClipWarningLevel::PreClipWarning => {
                    warning_channel_count += 1
                }
                ClipWarningLevel::HeadroomCaution | ClipWarningLevel::Safe => {}
            }
        }

        if worst_margin_db_x100 == i32::MAX {
            worst_margin_db_x100 = 0;
        }

        let max_bus_utilization_bps = self
            .buses
            .values()
            .map(|b| b.utilization_bps(b.active_draw_ma_x10))
            .max()
            .unwrap_or(0);

        BankHealthSummary {
            total_channels: self.channels.len(),
            phantom_active_count,
            fault_tripped_count,
            linked_group_count: self.link_groups.len(),
            clipped_channel_count,
            warning_channel_count,
            worst_margin_db_x100,
            max_bus_utilization_bps,
        }
    }
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn sanitize_field(s: &str) -> String {
    s.replace(['|', '\n', '\r'], "_")
}

pub fn encode_bank_snapshot(bank: &PreampBank) -> Result<String, PreampGuardError> {
    if bank.channels.is_empty() {
        return Err(PreampGuardError::EmptyBank);
    }
    let mut body = String::new();
    body.push_str("HEADER|PREAMP_GUARD_V1\n");
    for bus in bank.buses.values() {
        body.push_str(&format!(
            "BUS|{}|{}|{}|{}|{}|{}|{}\n",
            bus.bus_id.0,
            bus.nominal_voltage_mv,
            bus.min_voltage_mv,
            bus.max_voltage_mv,
            bus.max_current_ma_x10,
            bus.active_draw_ma_x10,
            if bus.fault_latched { 1 } else { 0 }
        ));
    }
    for ch in bank.channels.values() {
        body.push_str(&format!(
            "CH|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
            ch.id.0,
            sanitize_field(&ch.label),
            ch.bus_id.0,
            ch.spec.connector.code(),
            ch.spec.min_gain_db_x100,
            ch.spec.max_gain_db_x100,
            ch.spec.gain_step_db_x100,
            ch.spec.pad_attenuation_db_x100,
            if ch.spec.supports_phantom_48v { 1 } else { 0 },
            ch.spec.phantom_nominal_draw_ma_x10,
            ch.mic_kind.code(),
            ch.gain_db_x100,
            ch.trim_db_x100,
            if ch.pad_engaged { 1 } else { 0 },
            if ch.muted { 1 } else { 0 },
            ch.phantom_state.code(),
            ch.phantom_fault.code(),
            ch.interlock.code(),
        ));
    }
    for grp in bank.link_groups.values() {
        let member_list: Vec<String> = grp.members.iter().map(|m| m.0.to_string()).collect();
        body.push_str(&format!(
            "GRP|{}|{}|{}|{}|{}|{}\n",
            grp.group_id.0,
            sanitize_field(&grp.name),
            grp.mode.code(),
            grp.primary_channel.0,
            member_list.join(","),
            if grp.clamp_preserving_relative_span {
                1
            } else {
                0
            }
        ));
    }
    let checksum = fnv1a_64(body.as_bytes());
    body.push_str(&format!("CHECKSUM|{:016x}\n", checksum));
    Ok(body)
}

pub fn decode_bank_snapshot(input: &str) -> Result<PreampBank, PreampGuardError> {
    let mut bank = PreampBank::new();
    let mut verified_checksum = false;
    let mut payload = String::new();
    let mut saw_header = false;

    for raw_line in input.lines() {
        if raw_line.is_empty() {
            continue;
        }
        if let Some(hex_str) = raw_line.strip_prefix("CHECKSUM|") {
            let expected = u64::from_str_radix(hex_str, 16).map_err(|_| {
                PreampGuardError::CodecFormatError("校验和十六进制格式非法".to_string())
            })?;
            let actual = fnv1a_64(payload.as_bytes());
            if actual != expected {
                return Err(PreampGuardError::ChecksumMismatch(actual, expected));
            }
            verified_checksum = true;
            continue;
        }
        payload.push_str(raw_line);
        payload.push('\n');

        let parts: Vec<&str> = raw_line.split('|').collect();
        match parts.first().copied() {
            Some("HEADER") => {
                if parts.get(1).copied() != Some("PREAMP_GUARD_V1") {
                    return Err(PreampGuardError::CodecFormatError(
                        "不支持的快照协议版本".to_string(),
                    ));
                }
                saw_header = true;
            }
            Some("BUS") => {
                if parts.len() != 8 {
                    return Err(PreampGuardError::CodecFormatError(
                        "母线记录字段数量异常".to_string(),
                    ));
                }
                let bus = PhantomBusSpec {
                    bus_id: BusId(parse_u8(parts[1], "母线编号")?),
                    nominal_voltage_mv: parse_u32(parts[2], "标称电压")?,
                    min_voltage_mv: parse_u32(parts[3], "最低电压")?,
                    max_voltage_mv: parse_u32(parts[4], "最高电压")?,
                    max_current_ma_x10: parse_u32(parts[5], "最大电流")?,
                    active_draw_ma_x10: parse_u32(parts[6], "当前电流")?,
                    fault_latched: parse_bool01(parts[7], "故障锁存")?,
                };
                bank.add_bus(bus)?;
            }
            Some("CH") => {
                if parts.len() != 19 {
                    return Err(PreampGuardError::CodecFormatError(
                        "通道记录字段数量异常".to_string(),
                    ));
                }
                let spec = PreampHardwareSpec {
                    connector: InputConnectorKind::from_code(parts[4])?,
                    min_gain_db_x100: parse_i32(parts[5], "最小增益")?,
                    max_gain_db_x100: parse_i32(parts[6], "最大增益")?,
                    gain_step_db_x100: parse_i32(parts[7], "增益步进")?,
                    pad_attenuation_db_x100: parse_i32(parts[8], "Pad 衰减")?,
                    max_input_level_dbu_x10: 240,
                    adc_clip_dbfs_x100: 0,
                    supports_phantom_48v: parse_bool01(parts[9], "幻象供电支持")?,
                    phantom_nominal_draw_ma_x10: parse_u32(parts[10], "标称电流")?,
                };
                let phantom_state = PhantomState::from_code(parts[16])?;
                let draw = if phantom_state.is_energized() {
                    spec.phantom_nominal_draw_ma_x10
                } else {
                    0
                };
                let ch = PreampChannel {
                    id: ChannelId(parse_u16(parts[1], "通道编号")?),
                    label: parts[2].to_string(),
                    bus_id: BusId(parse_u8(parts[3], "所属母线")?),
                    spec,
                    mic_kind: MicrophoneKind::from_code(parts[11])?,
                    gain_db_x100: parse_i32(parts[12], "当前增益")?,
                    trim_db_x100: parse_i32(parts[13], "微调增益")?,
                    pad_engaged: parse_bool01(parts[14], "Pad 状态")?,
                    hpf_enabled: false,
                    hpf_freq_hz: 80,
                    phase_inverted: false,
                    muted: parse_bool01(parts[15], "静音状态")?,
                    phantom_state,
                    phantom_fault: PhantomFaultKind::from_code(parts[17])?,
                    operator_confirmed_phantom: false,
                    phantom_current_ma_x10: draw,
                    interlock: SafetyInterlockState::from_code(parts[18])?,
                    link_group_id: None,
                    meters: ChannelMeters::default(),
                    last_updated_ms: 0,
                };
                bank.add_channel(ch)?;
            }
            Some("GRP") => {
                if parts.len() != 7 {
                    return Err(PreampGuardError::CodecFormatError(
                        "联动组记录字段数量异常".to_string(),
                    ));
                }
                let mut members = BTreeSet::new();
                for token in parts[5].split(',') {
                    if !token.is_empty() {
                        members.insert(ChannelId(parse_u16(token, "联动组成员")?));
                    }
                }
                let group = GainLinkGroup {
                    group_id: LinkGroupId(parse_u16(parts[1], "联动组编号")?),
                    name: parts[2].to_string(),
                    mode: GainLinkMode::from_code(parts[3])?,
                    primary_channel: ChannelId(parse_u16(parts[4], "主控通道")?),
                    members,
                    member_offsets_db_x100: BTreeMap::new(),
                    link_pad: true,
                    link_phantom: false,
                    link_phase: false,
                    link_hpf: false,
                    link_mute: true,
                    clamp_preserving_relative_span: parse_bool01(parts[6], "保持相对跨度")?,
                };
                bank.create_link_group(group)?;
            }
            _ => {
                return Err(PreampGuardError::CodecFormatError(format!(
                    "无法识别的快照记录行：{}",
                    raw_line
                )));
            }
        }
    }

    if !saw_header {
        return Err(PreampGuardError::CodecFormatError(
            "快照缺少 HEADER 协议头".to_string(),
        ));
    }
    if !verified_checksum {
        return Err(PreampGuardError::CodecFormatError(
            "快照缺少 CHECKSUM 完整性校验行".to_string(),
        ));
    }
    Ok(bank)
}

fn parse_u8(s: &str, field: &str) -> Result<u8, PreampGuardError> {
    s.parse::<u8>().map_err(|_| {
        PreampGuardError::CodecFormatError(format!("字段 {} 解析 u8 失败：{}", field, s))
    })
}

fn parse_u16(s: &str, field: &str) -> Result<u16, PreampGuardError> {
    s.parse::<u16>().map_err(|_| {
        PreampGuardError::CodecFormatError(format!("字段 {} 解析 u16 失败：{}", field, s))
    })
}

fn parse_u32(s: &str, field: &str) -> Result<u32, PreampGuardError> {
    s.parse::<u32>().map_err(|_| {
        PreampGuardError::CodecFormatError(format!("字段 {} 解析 u32 失败：{}", field, s))
    })
}

fn parse_i32(s: &str, field: &str) -> Result<i32, PreampGuardError> {
    s.parse::<i32>().map_err(|_| {
        PreampGuardError::CodecFormatError(format!("字段 {} 解析 i32 失败：{}", field, s))
    })
}

fn parse_bool01(s: &str, field: &str) -> Result<bool, PreampGuardError> {
    match s {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(PreampGuardError::CodecFormatError(format!(
            "字段 {} 布尔标记非法：{}",
            field, s
        ))),
    }
}
