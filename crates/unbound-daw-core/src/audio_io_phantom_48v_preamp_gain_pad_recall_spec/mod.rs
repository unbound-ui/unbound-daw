use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const IEC_61938_NOMINAL_MV: u32 = 48_000;
const IEC_61938_MIN_MV: u32 = 44_000;
const IEC_61938_MAX_MV: u32 = 52_000;
const IEC_61938_MAX_CHANNEL_MA_TENTH: u32 = 100;
const MAX_SCENE_CHANNELS: usize = 512;
const MAX_TRIM_DB_TENTH: i32 = 240;
const MIN_TRIM_DB_TENTH: i32 = -240;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 2048;
const DEFAULT_MAX_UNDO_DEPTH: usize = 32;

pub type SpecResult<T> = Result<T, RecallSpecError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecallSpecError {
    ChannelNotFound(u32),
    ChannelAlreadyExists(u32),
    RailNotFound(u32),
    RailAlreadyExists(u32),
    SceneNotFound(u64),
    SceneAlreadyExists(u64),
    LinkGroupNotFound(u32),
    EmptyLabel,
    InvalidGainRange {
        min: i32,
        max: i32,
    },
    InvalidGainStep(i32),
    InvalidHpfRange {
        min: u32,
        max: u32,
    },
    InvalidHpfFrequency {
        freq_hz: u32,
        min: u32,
        max: u32,
    },
    UnsupportedPad(PadAttenuationDb),
    UnsupportedImpedance(ImpedancePreset),
    UnsupportedHpfSlope(HighPassSlope),
    UnsupportedConnector(InputConnectorKind),
    TrimOutOfRange {
        value: i32,
        min: i32,
        max: i32,
    },
    PhantomNotSupported(u32),
    PhantomInterlockBlocked {
        channel_id: u32,
        reasons: Vec<InterlockReason>,
    },
    PhantomConfirmationRequired(u32),
    PhantomRailBudgetExceeded {
        bank_id: u32,
        requested: u32,
        available: u32,
    },
    PhantomRailChannelLimitReached {
        bank_id: u32,
        limit: usize,
    },
    PhantomRailVoltageFault {
        bank_id: u32,
        voltage_mv: u32,
    },
    PhantomFaultLatched(u32),
    MuteRequiredBeforeSwitch(u32),
    SceneChecksumMismatch {
        scene_id: u64,
        stored: u64,
        computed: u64,
    },
    SceneCapacityExceeded {
        count: usize,
        limit: usize,
    },
    EmptyUndoStack,
    InvalidRampDuration(u32),
    InvalidRailWindow {
        min_mv: u32,
        max_mv: u32,
    },
    DuplicateLinkChannel {
        group_id: u32,
        channel_id: u32,
    },
    LinkGroupTooSmall(u32),
    StateInvariantViolation(String),
}

impl fmt::Display for RecallSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelNotFound(id) => write!(f, "未找到话放通道 {id}"),
            Self::ChannelAlreadyExists(id) => write!(f, "话放通道 {id} 已存在"),
            Self::RailNotFound(id) => write!(f, "未找到 48V 供电母线 {id}"),
            Self::RailAlreadyExists(id) => write!(f, "48V 供电母线 {id} 已存在"),
            Self::SceneNotFound(id) => write!(f, "未找到召回场景 {id}"),
            Self::SceneAlreadyExists(id) => write!(f, "召回场景 {id} 已存在"),
            Self::LinkGroupNotFound(id) => write!(f, "未找到联动分组 {id}"),
            Self::EmptyLabel => write!(f, "名称或标签不能为空"),
            Self::InvalidGainRange { min, max } => write!(f, "增益范围无效：{min} 至 {max}"),
            Self::InvalidGainStep(step) => write!(f, "增益步进值 {step} 必须大于零"),
            Self::InvalidHpfRange { min, max } => write!(f, "高通频率范围无效：{min} 至 {max}"),
            Self::InvalidHpfFrequency { freq_hz, min, max } => {
                write!(f, "高通频率 {freq_hz} Hz 超出 [{min}, {max}] Hz")
            }
            Self::UnsupportedPad(pad) => write!(f, "不支持衰减档位 {}", pad.label_zh()),
            Self::UnsupportedImpedance(imp) => write!(f, "不支持输入阻抗 {}", imp.label_zh()),
            Self::UnsupportedHpfSlope(slope) => write!(f, "不支持高通斜率 {}", slope.label_zh()),
            Self::UnsupportedConnector(conn) => write!(f, "不支持接口类型 {}", conn.label_zh()),
            Self::TrimOutOfRange { value, min, max } => {
                write!(f, "微调值 {value} 超出 [{min}, {max}]")
            }
            Self::PhantomNotSupported(id) => write!(f, "通道 {id} 不支持 48V 幻象供电"),
            Self::PhantomInterlockBlocked {
                channel_id,
                reasons,
            } => {
                let labels: Vec<&str> = reasons.iter().map(|r| r.label_zh()).collect();
                write!(f, "通道 {channel_id} 幻象联锁阻止：{}", labels.join("、"))
            }
            Self::PhantomConfirmationRequired(id) => {
                write!(f, "通道 {id} 话筒类型未明，开启 48V 前需人工确认")
            }
            Self::PhantomRailBudgetExceeded {
                bank_id,
                requested,
                available,
            } => {
                write!(f, "母线 {bank_id} 电流不足：需 {requested}，剩 {available}")
            }
            Self::PhantomRailChannelLimitReached { bank_id, limit } => {
                write!(f, "母线 {bank_id} 已达并发通道上限 {limit}")
            }
            Self::PhantomRailVoltageFault {
                bank_id,
                voltage_mv,
            } => {
                write!(f, "母线 {bank_id} 电压异常：{voltage_mv} mV")
            }
            Self::PhantomFaultLatched(id) => write!(f, "通道 {id} 存在未清除的故障锁存"),
            Self::MuteRequiredBeforeSwitch(id) => write!(f, "通道 {id} 切换前必须静音"),
            Self::SceneChecksumMismatch {
                scene_id,
                stored,
                computed,
            } => {
                write!(
                    f,
                    "场景 {scene_id} 校验和不匹配：{stored:#018x} != {computed:#018x}"
                )
            }
            Self::SceneCapacityExceeded { count, limit } => {
                write!(f, "场景通道数 {count} 超过上限 {limit}")
            }
            Self::EmptyUndoStack => write!(f, "没有可撤销的召回记录"),
            Self::InvalidRampDuration(ms) => write!(f, "斜坡时长 {ms} ms 无效"),
            Self::InvalidRailWindow { min_mv, max_mv } => {
                write!(f, "母线电压窗口无效：{min_mv} 至 {max_mv} mV")
            }
            Self::DuplicateLinkChannel {
                group_id,
                channel_id,
            } => {
                write!(f, "通道 {channel_id} 已属于联动分组 {group_id}")
            }
            Self::LinkGroupTooSmall(group_id) => write!(f, "联动分组 {group_id} 至少需要 2 个通道"),
            Self::StateInvariantViolation(msg) => write!(f, "状态不变量校验失败：{msg}"),
        }
    }
}

impl std::error::Error for RecallSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputConnectorKind {
    XlrBalanced,
    TrsLine,
    HiZInstrument,
    ComboXlrTrs,
    DanteStageBox,
    MadiStageBox,
    Aes67Network,
}

impl InputConnectorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::XlrBalanced => "平衡 XLR 接口",
            Self::TrsLine => "TRS 线路接口",
            Self::HiZInstrument => "高阻乐器接口",
            Self::ComboXlrTrs => "XLR/TRS 复合接口",
            Self::DanteStageBox => "Dante 舞台箱通道",
            Self::MadiStageBox => "MADI 舞台箱通道",
            Self::Aes67Network => "AES67 网络通道",
        }
    }

    pub fn supports_phantom_electrically(self) -> bool {
        !matches!(self, Self::TrsLine | Self::HiZInstrument)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MicrophoneClass {
    Dynamic,
    RibbonPassive,
    RibbonActive,
    CondenserLargeDiaphragm,
    CondenserSmallDiaphragm,
    DirectBoxPassive,
    DirectBoxActive,
    LineLevelSource,
    InstrumentPassive,
    Unknown,
}

impl MicrophoneClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Dynamic => "动圈话筒",
            Self::RibbonPassive => "无源铝带话筒",
            Self::RibbonActive => "有源铝带话筒",
            Self::CondenserLargeDiaphragm => "大振膜电容话筒",
            Self::CondenserSmallDiaphragm => "小振膜电容话筒",
            Self::DirectBoxPassive => "无源 DI 盒",
            Self::DirectBoxActive => "有源 DI 盒",
            Self::LineLevelSource => "线路电平音源",
            Self::InstrumentPassive => "无源乐器直插",
            Self::Unknown => "未知类型",
        }
    }

    pub fn phantom_safety_level(self) -> PhantomSafetyLevel {
        match self {
            Self::CondenserLargeDiaphragm
            | Self::CondenserSmallDiaphragm
            | Self::RibbonActive
            | Self::DirectBoxActive => PhantomSafetyLevel::Required,
            Self::Dynamic | Self::DirectBoxPassive => PhantomSafetyLevel::Safe,
            Self::Unknown => PhantomSafetyLevel::Caution,
            Self::RibbonPassive | Self::LineLevelSource | Self::InstrumentPassive => {
                PhantomSafetyLevel::Blocked
            }
        }
    }

    pub fn typical_draw_ma_tenth(self) -> u32 {
        match self {
            Self::CondenserLargeDiaphragm => 45,
            Self::CondenserSmallDiaphragm => 32,
            Self::RibbonActive => 40,
            Self::DirectBoxActive => 38,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhantomSafetyLevel {
    Safe,
    Caution,
    Blocked,
    Required,
}

impl PhantomSafetyLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Safe => "安全兼容",
            Self::Caution => "需确认",
            Self::Blocked => "禁止供电",
            Self::Required => "需要 48V",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhantomPowerState {
    Off,
    RampingUp,
    On,
    RampingDown,
    FaultLatched,
    InterlockLocked,
}

impl PhantomPowerState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "已关闭",
            Self::RampingUp => "升压中",
            Self::On => "已开启",
            Self::RampingDown => "降压中",
            Self::FaultLatched => "故障锁存",
            Self::InterlockLocked => "联锁锁定",
        }
    }

    pub fn is_energized(self) -> bool {
        matches!(self, Self::RampingUp | Self::On | Self::RampingDown)
    }

    pub fn requested_on(self) -> bool {
        matches!(self, Self::RampingUp | Self::On)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PadAttenuationDb {
    Off,
    Minus10Db,
    Minus15Db,
    Minus20Db,
    Minus26Db,
    Minus30Db,
}

impl PadAttenuationDb {
    pub fn attenuation_db_tenth(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::Minus10Db => 100,
            Self::Minus15Db => 150,
            Self::Minus20Db => 200,
            Self::Minus26Db => 260,
            Self::Minus30Db => 300,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭衰减",
            Self::Minus10Db => "-10 dB 衰减",
            Self::Minus15Db => "-15 dB 衰减",
            Self::Minus20Db => "-20 dB 衰减",
            Self::Minus26Db => "-26 dB 衰减",
            Self::Minus30Db => "-30 dB 衰减",
        }
    }

    pub fn code_id(self) -> u8 {
        (self.attenuation_db_tenth() / 10) as u8
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ImpedancePreset {
    Low300Ohm,
    Standard1500Ohm,
    Medium3000Ohm,
    High10000Ohm,
    Instrument1MOhm,
}

impl ImpedancePreset {
    pub fn ohms(self) -> u32 {
        match self {
            Self::Low300Ohm => 300,
            Self::Standard1500Ohm => 1_500,
            Self::Medium3000Ohm => 3_000,
            Self::High10000Ohm => 10_000,
            Self::Instrument1MOhm => 1_000_000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low300Ohm => "300 欧姆低阻",
            Self::Standard1500Ohm => "1.5 千欧标准",
            Self::Medium3000Ohm => "3 千欧中阻",
            Self::High10000Ohm => "10 千欧高阻",
            Self::Instrument1MOhm => "1 兆欧乐器高阻",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Low300Ohm => 1,
            Self::Standard1500Ohm => 2,
            Self::Medium3000Ohm => 3,
            Self::High10000Ohm => 4,
            Self::Instrument1MOhm => 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HighPassSlope {
    Bypass,
    Db6PerOct,
    Db12PerOct,
    Db18PerOct,
    Db24PerOct,
}

impl HighPassSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "直通",
            Self::Db6PerOct => "6 dB/倍频程",
            Self::Db12PerOct => "12 dB/倍频程",
            Self::Db18PerOct => "18 dB/倍频程",
            Self::Db24PerOct => "24 dB/倍频程",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Bypass => 0,
            Self::Db6PerOct => 6,
            Self::Db12PerOct => 12,
            Self::Db18PerOct => 18,
            Self::Db24PerOct => 24,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相",
            Self::Inverted => "反相",
        }
    }

    pub fn code_id(self) -> u8 {
        u8::from(self == Self::Inverted)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreampHardwareTopology {
    DigitallyControlledAnalog,
    StageBoxRemote,
}

impl PreampHardwareTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DigitallyControlledAnalog => "数控模拟话放",
            Self::StageBoxRemote => "远程舞台箱话放",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallMode {
    Immediate,
    CrossfadeRamp,
    WaitForMute,
    SafeRecallProtected,
    StageBoxBatch,
}

impl RecallMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::CrossfadeRamp => "斜坡渐变切换",
            Self::WaitForMute => "静音后切换",
            Self::SafeRecallProtected => "安全保护召回",
            Self::StageBoxBatch => "舞台箱批量召回",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecallOutcomeStatus {
    Applied,
    DeferredForMute,
    BlockedByInterlock,
    BlockedBySafeFlag,
    ClampedToRange,
    FailedValidation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterlockReason {
    PassiveRibbonProtection,
    LineOrHiZConnector,
    SafeLockEngaged,
    MuteRequiredBeforeSwitch,
    OvercurrentFaultLatched,
    UnderVoltageBrownout,
    CrossGroupLimitExceeded,
    ExternalPatchbayOverride,
}

impl InterlockReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PassiveRibbonProtection => "无源铝带防烧保护",
            Self::LineOrHiZConnector => "线路或高阻接口禁止供电",
            Self::SafeLockEngaged => "幻象安全锁已启用",
            Self::MuteRequiredBeforeSwitch => "切换前必须静音",
            Self::OvercurrentFaultLatched => "过流故障已锁存",
            Self::UnderVoltageBrownout => "供电母线欠压保护",
            Self::CrossGroupLimitExceeded => "跨母线通道数量超限",
            Self::ExternalPatchbayOverride => "外部跳线盘覆盖锁定",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PowerRailHealth {
    Nominal,
    WarningLow,
    WarningHigh,
    BrownoutTrip,
    OvercurrentTrip,
}

impl PowerRailHealth {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Nominal => "正常",
            Self::WarningLow => "偏低告警",
            Self::WarningHigh => "偏高告警",
            Self::BrownoutTrip => "欠压跳闸",
            Self::OvercurrentTrip => "过流跳闸",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLinkMode {
    Independent,
    StereoPaired,
    GroupLinked,
}

impl ChannelLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Independent => "独立通道",
            Self::StereoPaired => "立体声配对",
            Self::GroupLinked => "编组联动",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SceneScopeFilter {
    AllChannels,
    SelectedChannels(BTreeSet<u32>),
    ExcludingSafeLocked,
    GainAndPadOnly,
    PhantomOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HighPassFilterSpec {
    pub enabled: bool,
    pub frequency_hz: u32,
    pub slope: HighPassSlope,
}

impl Default for HighPassFilterSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            frequency_hz: 80,
            slope: HighPassSlope::Bypass,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreampCapabilities {
    pub topology: PreampHardwareTopology,
    pub min_gain_db_tenth: i32,
    pub max_gain_db_tenth: i32,
    pub step_db_tenth: i32,
    pub supported_connectors: BTreeSet<InputConnectorKind>,
    pub supported_pads: BTreeSet<PadAttenuationDb>,
    pub supports_phantom_48v: bool,
    pub phantom_ramp_ms: u32,
    pub phantom_max_current_ma_tenth: u32,
    pub gain_ramp_ms: u32,
    pub supported_impedances: BTreeSet<ImpedancePreset>,
    pub supported_hpf_slopes: BTreeSet<HighPassSlope>,
    pub hpf_min_hz: u32,
    pub hpf_max_hz: u32,
    pub ein_dbu_tenth: i32,
    pub max_input_level_pad_off_dbu_tenth: i32,
    pub max_input_level_pad_on_dbu_tenth: i32,
}

impl PreampCapabilities {
    pub fn standard_studio_dca() -> Self {
        let supported_connectors = BTreeSet::from([
            InputConnectorKind::XlrBalanced,
            InputConnectorKind::TrsLine,
            InputConnectorKind::HiZInstrument,
            InputConnectorKind::ComboXlrTrs,
        ]);
        let supported_pads = BTreeSet::from([
            PadAttenuationDb::Off,
            PadAttenuationDb::Minus10Db,
            PadAttenuationDb::Minus20Db,
        ]);
        let supported_impedances = BTreeSet::from([
            ImpedancePreset::Low300Ohm,
            ImpedancePreset::Standard1500Ohm,
            ImpedancePreset::Medium3000Ohm,
            ImpedancePreset::High10000Ohm,
            ImpedancePreset::Instrument1MOhm,
        ]);
        let supported_hpf_slopes = BTreeSet::from([
            HighPassSlope::Bypass,
            HighPassSlope::Db12PerOct,
            HighPassSlope::Db18PerOct,
            HighPassSlope::Db24PerOct,
        ]);
        Self {
            topology: PreampHardwareTopology::DigitallyControlledAnalog,
            min_gain_db_tenth: 0,
            max_gain_db_tenth: 720,
            step_db_tenth: 5,
            supported_connectors,
            supported_pads,
            supports_phantom_48v: true,
            phantom_ramp_ms: 850,
            phantom_max_current_ma_tenth: IEC_61938_MAX_CHANNEL_MA_TENTH,
            gain_ramp_ms: 120,
            supported_impedances,
            supported_hpf_slopes,
            hpf_min_hz: 20,
            hpf_max_hz: 400,
            ein_dbu_tenth: -1290,
            max_input_level_pad_off_dbu_tenth: 80,
            max_input_level_pad_on_dbu_tenth: 280,
        }
    }

    pub fn stagebox_remote_unit() -> Self {
        let supported_connectors = BTreeSet::from([
            InputConnectorKind::DanteStageBox,
            InputConnectorKind::MadiStageBox,
            InputConnectorKind::Aes67Network,
            InputConnectorKind::XlrBalanced,
        ]);
        let supported_pads = BTreeSet::from([
            PadAttenuationDb::Off,
            PadAttenuationDb::Minus15Db,
            PadAttenuationDb::Minus20Db,
            PadAttenuationDb::Minus26Db,
        ]);
        let supported_impedances = BTreeSet::from([
            ImpedancePreset::Standard1500Ohm,
            ImpedancePreset::Medium3000Ohm,
        ]);
        let supported_hpf_slopes = BTreeSet::from([
            HighPassSlope::Bypass,
            HighPassSlope::Db6PerOct,
            HighPassSlope::Db12PerOct,
        ]);
        Self {
            topology: PreampHardwareTopology::StageBoxRemote,
            min_gain_db_tenth: -120,
            max_gain_db_tenth: 660,
            step_db_tenth: 10,
            supported_connectors,
            supported_pads,
            supports_phantom_48v: true,
            phantom_ramp_ms: 1200,
            phantom_max_current_ma_tenth: IEC_61938_MAX_CHANNEL_MA_TENTH,
            gain_ramp_ms: 160,
            supported_impedances,
            supported_hpf_slopes,
            hpf_min_hz: 30,
            hpf_max_hz: 320,
            ein_dbu_tenth: -1275,
            max_input_level_pad_off_dbu_tenth: 100,
            max_input_level_pad_on_dbu_tenth: 300,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.min_gain_db_tenth >= self.max_gain_db_tenth {
            return Err(RecallSpecError::InvalidGainRange {
                min: self.min_gain_db_tenth,
                max: self.max_gain_db_tenth,
            });
        }
        if self.step_db_tenth <= 0 {
            return Err(RecallSpecError::InvalidGainStep(self.step_db_tenth));
        }
        if self.hpf_min_hz >= self.hpf_max_hz {
            return Err(RecallSpecError::InvalidHpfRange {
                min: self.hpf_min_hz,
                max: self.hpf_max_hz,
            });
        }
        if self.phantom_ramp_ms == 0 || self.gain_ramp_ms == 0 {
            return Err(RecallSpecError::InvalidRampDuration(0));
        }
        Ok(())
    }

    pub fn clamp_and_quantize_gain(&self, gain_db_tenth: i32) -> (i32, bool) {
        let clamped = gain_db_tenth.clamp(self.min_gain_db_tenth, self.max_gain_db_tenth);
        let offset = clamped - self.min_gain_db_tenth;
        let step = self.step_db_tenth.max(1);
        let rounded_steps = (offset + step / 2) / step;
        let quantized = (self.min_gain_db_tenth + rounded_steps * step)
            .clamp(self.min_gain_db_tenth, self.max_gain_db_tenth);
        (quantized, quantized != gain_db_tenth)
    }

    pub fn validate_pad(&self, pad: PadAttenuationDb) -> SpecResult<()> {
        if self.supported_pads.contains(&pad) {
            Ok(())
        } else {
            Err(RecallSpecError::UnsupportedPad(pad))
        }
    }

    pub fn validate_impedance(&self, impedance: ImpedancePreset) -> SpecResult<()> {
        if self.supported_impedances.contains(&impedance) {
            Ok(())
        } else {
            Err(RecallSpecError::UnsupportedImpedance(impedance))
        }
    }

    pub fn validate_connector(&self, connector: InputConnectorKind) -> SpecResult<()> {
        if self.supported_connectors.contains(&connector) {
            Ok(())
        } else {
            Err(RecallSpecError::UnsupportedConnector(connector))
        }
    }

    pub fn validate_hpf(&self, hpf: &HighPassFilterSpec) -> SpecResult<()> {
        if !self.supported_hpf_slopes.contains(&hpf.slope) {
            return Err(RecallSpecError::UnsupportedHpfSlope(hpf.slope));
        }
        if hpf.enabled && (hpf.frequency_hz < self.hpf_min_hz || hpf.frequency_hz > self.hpf_max_hz)
        {
            return Err(RecallSpecError::InvalidHpfFrequency {
                freq_hz: hpf.frequency_hz,
                min: self.hpf_min_hz,
                max: self.hpf_max_hz,
            });
        }
        Ok(())
    }

    pub fn max_input_for_pad(&self, pad: PadAttenuationDb) -> i32 {
        match pad {
            PadAttenuationDb::Off => self.max_input_level_pad_off_dbu_tenth,
            _ => self
                .max_input_level_pad_on_dbu_tenth
                .max(self.max_input_level_pad_off_dbu_tenth + pad.attenuation_db_tenth()),
        }
    }

    pub fn best_pad_for_peak(
        &self,
        projected_peak_dbu_tenth: i32,
        margin_db_tenth: i32,
    ) -> PadAttenuationDb {
        let required_max = projected_peak_dbu_tenth.saturating_add(margin_db_tenth);
        self.supported_pads
            .iter()
            .filter(|p| self.max_input_for_pad(**p) >= required_max)
            .min_by_key(|p| p.attenuation_db_tenth())
            .copied()
            .or_else(|| {
                self.supported_pads
                    .iter()
                    .max_by_key(|p| p.attenuation_db_tenth())
                    .copied()
            })
            .unwrap_or(PadAttenuationDb::Off)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreampChannelState {
    pub channel_id: u32,
    pub label: String,
    pub bank_id: u32,
    pub connector: InputConnectorKind,
    pub mic_class: MicrophoneClass,
    pub gain_db_tenth: i32,
    pub trim_db_tenth: i32,
    pub pad: PadAttenuationDb,
    pub phantom: PhantomPowerState,
    pub polarity: PolarityState,
    pub impedance: ImpedancePreset,
    pub hpf: HighPassFilterSpec,
    pub muted: bool,
    pub phantom_safe_lock: bool,
    pub recall_safe: bool,
    pub phantom_confirmed: bool,
    pub external_patchbay_lock: bool,
    pub estimated_draw_ma_tenth: u32,
    pub link_mode: ChannelLinkMode,
    pub link_group_id: Option<u32>,
    pub revision: u64,
}

impl PreampChannelState {
    pub fn new(
        channel_id: u32,
        label: String,
        bank_id: u32,
        connector: InputConnectorKind,
        mic_class: MicrophoneClass,
    ) -> SpecResult<Self> {
        if label.trim().is_empty() {
            return Err(RecallSpecError::EmptyLabel);
        }
        Ok(Self {
            channel_id,
            label,
            bank_id,
            connector,
            mic_class,
            gain_db_tenth: 0,
            trim_db_tenth: 0,
            pad: PadAttenuationDb::Off,
            phantom: PhantomPowerState::Off,
            polarity: PolarityState::Normal,
            impedance: ImpedancePreset::Standard1500Ohm,
            hpf: HighPassFilterSpec::default(),
            muted: true,
            phantom_safe_lock: false,
            recall_safe: false,
            phantom_confirmed: false,
            external_patchbay_lock: false,
            estimated_draw_ma_tenth: mic_class.typical_draw_ma_tenth(),
            link_mode: ChannelLinkMode::Independent,
            link_group_id: None,
            revision: 1,
        })
    }

    pub fn effective_gain_db_tenth(&self) -> i32 {
        self.gain_db_tenth
            .saturating_sub(self.pad.attenuation_db_tenth())
            .saturating_add(self.trim_db_tenth)
    }

    pub fn to_recall_target(&self) -> ChannelRecallTarget {
        ChannelRecallTarget {
            channel_id: self.channel_id,
            gain_db_tenth: self.gain_db_tenth,
            trim_db_tenth: self.trim_db_tenth,
            pad: self.pad,
            phantom_enabled: self.phantom.requested_on(),
            polarity: self.polarity,
            impedance: self.impedance,
            hpf: self.hpf.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhantomRailBudget {
    pub bank_id: u32,
    pub nominal_voltage_mv: u32,
    pub measured_voltage_mv: u32,
    pub min_operating_voltage_mv: u32,
    pub max_operating_voltage_mv: u32,
    pub max_total_current_ma_tenth: u32,
    pub max_active_channels: usize,
    pub active_draw_ma_tenth: u32,
    pub active_channels: BTreeSet<u32>,
    pub overcurrent_tripped: bool,
}

impl PhantomRailBudget {
    pub fn iec_61938_default(
        bank_id: u32,
        max_total_current_ma_tenth: u32,
        max_active_channels: usize,
    ) -> SpecResult<Self> {
        if max_total_current_ma_tenth == 0 {
            return Err(RecallSpecError::PhantomRailBudgetExceeded {
                bank_id,
                requested: 1,
                available: 0,
            });
        }
        Ok(Self {
            bank_id,
            nominal_voltage_mv: IEC_61938_NOMINAL_MV,
            measured_voltage_mv: IEC_61938_NOMINAL_MV,
            min_operating_voltage_mv: IEC_61938_MIN_MV,
            max_operating_voltage_mv: IEC_61938_MAX_MV,
            max_total_current_ma_tenth,
            max_active_channels,
            active_draw_ma_tenth: 0,
            active_channels: BTreeSet::new(),
            overcurrent_tripped: false,
        })
    }

    pub fn set_voltage_window(&mut self, min_mv: u32, max_mv: u32) -> SpecResult<()> {
        if min_mv >= max_mv {
            return Err(RecallSpecError::InvalidRailWindow { min_mv, max_mv });
        }
        self.min_operating_voltage_mv = min_mv;
        self.max_operating_voltage_mv = max_mv;
        Ok(())
    }

    pub fn available_current_ma_tenth(&self) -> u32 {
        self.max_total_current_ma_tenth
            .saturating_sub(self.active_draw_ma_tenth)
    }

    pub fn health_status(&self) -> PowerRailHealth {
        if self.overcurrent_tripped || self.active_draw_ma_tenth > self.max_total_current_ma_tenth {
            return PowerRailHealth::OvercurrentTrip;
        }
        if self.measured_voltage_mv < self.min_operating_voltage_mv {
            return PowerRailHealth::BrownoutTrip;
        }
        if self.measured_voltage_mv >= self.max_operating_voltage_mv.saturating_sub(1_000) {
            return PowerRailHealth::WarningHigh;
        }
        if self.measured_voltage_mv <= self.min_operating_voltage_mv.saturating_add(1_000) {
            return PowerRailHealth::WarningLow;
        }
        PowerRailHealth::Nominal
    }

    pub fn can_allocate(&self, channel_id: u32, requested_ma_tenth: u32) -> SpecResult<()> {
        if self.overcurrent_tripped {
            return Err(RecallSpecError::PhantomFaultLatched(channel_id));
        }
        if self.measured_voltage_mv < self.min_operating_voltage_mv
            || self.measured_voltage_mv > self.max_operating_voltage_mv
        {
            return Err(RecallSpecError::PhantomRailVoltageFault {
                bank_id: self.bank_id,
                voltage_mv: self.measured_voltage_mv,
            });
        }
        if !self.active_channels.contains(&channel_id) {
            if self.active_channels.len() >= self.max_active_channels {
                return Err(RecallSpecError::PhantomRailChannelLimitReached {
                    bank_id: self.bank_id,
                    limit: self.max_active_channels,
                });
            }
            let available = self.available_current_ma_tenth();
            if requested_ma_tenth > available {
                return Err(RecallSpecError::PhantomRailBudgetExceeded {
                    bank_id: self.bank_id,
                    requested: requested_ma_tenth,
                    available,
                });
            }
        }
        Ok(())
    }

    pub fn allocate(&mut self, channel_id: u32, requested_ma_tenth: u32) -> SpecResult<()> {
        self.can_allocate(channel_id, requested_ma_tenth)?;
        if self.active_channels.insert(channel_id) {
            self.active_draw_ma_tenth =
                self.active_draw_ma_tenth.saturating_add(requested_ma_tenth);
        }
        Ok(())
    }

    pub fn release(&mut self, channel_id: u32, draw_ma_tenth: u32) {
        if self.active_channels.remove(&channel_id) {
            self.active_draw_ma_tenth = self.active_draw_ma_tenth.saturating_sub(draw_ma_tenth);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterlockPolicy {
    pub block_passive_ribbon: bool,
    pub require_mute_on_phantom_toggle: bool,
    pub require_mute_on_pad_toggle: bool,
    pub require_confirmation_for_unknown_mic: bool,
    pub enforce_iec_61938_voltage_window: bool,
    pub max_single_step_gain_jump_db_tenth: i32,
    pub allow_phantom_on_combo_xlr: bool,
    pub strict_recall_safe_enforcement: bool,
    pub preserve_unity_on_manual_pad: bool,
}

impl Default for InterlockPolicy {
    fn default() -> Self {
        Self {
            block_passive_ribbon: true,
            require_mute_on_phantom_toggle: true,
            require_mute_on_pad_toggle: false,
            require_confirmation_for_unknown_mic: true,
            enforce_iec_61938_voltage_window: true,
            max_single_step_gain_jump_db_tenth: 240,
            allow_phantom_on_combo_xlr: true,
            strict_recall_safe_enforcement: true,
            preserve_unity_on_manual_pad: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InterlockDecision {
    pub allowed: bool,
    pub safety_level: PhantomSafetyLevel,
    pub reasons: Vec<InterlockReason>,
    pub requires_confirmation: bool,
}

pub fn evaluate_phantom_enable(
    channel: &PreampChannelState,
    caps: &PreampCapabilities,
    rail: &PhantomRailBudget,
    policy: &InterlockPolicy,
) -> InterlockDecision {
    let mut reasons = Vec::new();
    let mut requires_confirmation = false;
    if !caps.supports_phantom_48v
        || !channel.connector.supports_phantom_electrically()
        || (channel.connector == InputConnectorKind::ComboXlrTrs
            && !policy.allow_phantom_on_combo_xlr)
    {
        reasons.push(InterlockReason::LineOrHiZConnector);
    }
    if channel.phantom_safe_lock {
        reasons.push(InterlockReason::SafeLockEngaged);
    }
    if channel.external_patchbay_lock {
        reasons.push(InterlockReason::ExternalPatchbayOverride);
    }
    if channel.phantom == PhantomPowerState::FaultLatched || rail.overcurrent_tripped {
        reasons.push(InterlockReason::OvercurrentFaultLatched);
    }
    if policy.block_passive_ribbon
        && channel.mic_class.phantom_safety_level() == PhantomSafetyLevel::Blocked
    {
        reasons.push(InterlockReason::PassiveRibbonProtection);
    }
    if policy.require_mute_on_phantom_toggle && !channel.muted {
        reasons.push(InterlockReason::MuteRequiredBeforeSwitch);
    }
    if policy.enforce_iec_61938_voltage_window
        && matches!(
            rail.health_status(),
            PowerRailHealth::BrownoutTrip | PowerRailHealth::OvercurrentTrip
        )
    {
        reasons.push(InterlockReason::UnderVoltageBrownout);
    }
    if !rail.active_channels.contains(&channel.channel_id)
        && rail.active_channels.len() >= rail.max_active_channels
    {
        reasons.push(InterlockReason::CrossGroupLimitExceeded);
    }
    if policy.require_confirmation_for_unknown_mic
        && channel.mic_class == MicrophoneClass::Unknown
        && !channel.phantom_confirmed
    {
        requires_confirmation = true;
    }
    InterlockDecision {
        allowed: reasons.is_empty() && !requires_confirmation,
        safety_level: channel.mic_class.phantom_safety_level(),
        reasons,
        requires_confirmation,
    }
}

pub fn evaluate_phantom_disable(
    channel: &PreampChannelState,
    policy: &InterlockPolicy,
) -> InterlockDecision {
    let mut reasons = Vec::new();
    if channel.phantom_safe_lock {
        reasons.push(InterlockReason::SafeLockEngaged);
    }
    if channel.external_patchbay_lock {
        reasons.push(InterlockReason::ExternalPatchbayOverride);
    }
    if policy.require_mute_on_phantom_toggle && !channel.muted {
        reasons.push(InterlockReason::MuteRequiredBeforeSwitch);
    }
    InterlockDecision {
        allowed: reasons.is_empty(),
        safety_level: channel.mic_class.phantom_safety_level(),
        reasons,
        requires_confirmation: false,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainPadCompensationPlan {
    pub previous_gain_db_tenth: i32,
    pub previous_pad: PadAttenuationDb,
    pub target_gain_db_tenth: i32,
    pub target_pad: PadAttenuationDb,
    pub effective_delta_db_tenth: i32,
    pub digital_trim_compensation_db_tenth: i32,
    pub pad_transition_db_tenth: i32,
    pub unity_preserved: bool,
}

pub fn compute_gain_pad_compensation(
    previous_gain_db_tenth: i32,
    previous_pad: PadAttenuationDb,
    target_gain_db_tenth: i32,
    target_pad: PadAttenuationDb,
    caps: &PreampCapabilities,
) -> GainPadCompensationPlan {
    let pad_transition_db_tenth =
        previous_pad.attenuation_db_tenth() - target_pad.attenuation_db_tenth();
    let prev_effective = previous_gain_db_tenth - previous_pad.attenuation_db_tenth();
    let raw_target_effective = target_gain_db_tenth - target_pad.attenuation_db_tenth();
    let ideal_analog_gain = target_gain_db_tenth.saturating_sub(pad_transition_db_tenth);
    let (quantized_gain, _) = caps.clamp_and_quantize_gain(ideal_analog_gain);
    let residual = prev_effective - (quantized_gain - target_pad.attenuation_db_tenth());
    let trim_comp = residual.clamp(MIN_TRIM_DB_TENTH, MAX_TRIM_DB_TENTH);
    let unity_preserved =
        (quantized_gain - target_pad.attenuation_db_tenth() + trim_comp) == prev_effective;
    GainPadCompensationPlan {
        previous_gain_db_tenth,
        previous_pad,
        target_gain_db_tenth: quantized_gain,
        target_pad,
        effective_delta_db_tenth: raw_target_effective - prev_effective,
        digital_trim_compensation_db_tenth: trim_comp,
        pad_transition_db_tenth,
        unity_preserved,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PadOverloadAssessment {
    pub projected_peak_dbu_tenth: i32,
    pub max_safe_input_dbu_tenth: i32,
    pub headroom_db_tenth: i32,
    pub recommended_pad: PadAttenuationDb,
    pub overload_risk: bool,
}

pub fn assess_pad_overload(
    projected_peak_dbu_tenth: i32,
    current_pad: PadAttenuationDb,
    caps: &PreampCapabilities,
    margin_db_tenth: i32,
) -> PadOverloadAssessment {
    let max_safe_input_dbu_tenth = caps.max_input_for_pad(current_pad);
    let headroom_db_tenth = max_safe_input_dbu_tenth - projected_peak_dbu_tenth;
    let overload_risk = headroom_db_tenth < margin_db_tenth;
    let recommended_pad = if overload_risk {
        caps.best_pad_for_peak(projected_peak_dbu_tenth, margin_db_tenth)
    } else {
        current_pad
    };
    PadOverloadAssessment {
        projected_peak_dbu_tenth,
        max_safe_input_dbu_tenth,
        headroom_db_tenth,
        recommended_pad,
        overload_risk,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainRampPoint {
    pub offset_ms: u32,
    pub gain_db_tenth: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GainRampSchedule {
    pub channel_id: u32,
    pub start_gain_db_tenth: i32,
    pub end_gain_db_tenth: i32,
    pub duration_ms: u32,
    pub step_count: u32,
    pub points: Vec<GainRampPoint>,
}

pub fn build_gain_ramp_schedule(
    channel_id: u32,
    start_gain_db_tenth: i32,
    end_gain_db_tenth: i32,
    duration_ms: u32,
    caps: &PreampCapabilities,
) -> SpecResult<GainRampSchedule> {
    if duration_ms == 0 {
        return Err(RecallSpecError::InvalidRampDuration(duration_ms));
    }
    let delta = end_gain_db_tenth - start_gain_db_tenth;
    let step_unit = caps.step_db_tenth.max(1) as u32;
    let step_count = delta.unsigned_abs().div_ceil(step_unit).clamp(1, 64);
    let mut points = Vec::with_capacity((step_count + 1) as usize);
    for idx in 0..=step_count {
        let offset_ms = (duration_ms.saturating_mul(idx)) / step_count;
        let interp = start_gain_db_tenth + (delta * idx as i32) / step_count as i32;
        let (quantized, _) = caps.clamp_and_quantize_gain(interp);
        points.push(GainRampPoint {
            offset_ms,
            gain_db_tenth: quantized,
        });
    }
    Ok(GainRampSchedule {
        channel_id,
        start_gain_db_tenth,
        end_gain_db_tenth,
        duration_ms,
        step_count,
        points,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRecallTarget {
    pub channel_id: u32,
    pub gain_db_tenth: i32,
    pub trim_db_tenth: i32,
    pub pad: PadAttenuationDb,
    pub phantom_enabled: bool,
    pub polarity: PolarityState,
    pub impedance: ImpedancePreset,
    pub hpf: HighPassFilterSpec,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreampRecallScene {
    pub scene_id: u64,
    pub name: String,
    pub version: u32,
    pub description: String,
    pub author: String,
    pub created_epoch_ms: u64,
    pub checksum_fnv64: u64,
    pub channels: BTreeMap<u32, ChannelRecallTarget>,
    pub tags: BTreeSet<String>,
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV_PRIME)
}

fn fnv1a_u32(mut hash: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_i32(mut hash: u64, value: i32) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_str(mut hash: u64, text: &str) -> u64 {
    hash = fnv1a_u32(hash, text.len() as u32);
    for b in text.as_bytes() {
        hash = fnv1a_byte(hash, *b);
    }
    hash
}

impl PreampRecallScene {
    pub fn new(
        scene_id: u64,
        name: String,
        version: u32,
        description: String,
        author: String,
        created_epoch_ms: u64,
        channels: BTreeMap<u32, ChannelRecallTarget>,
        tags: BTreeSet<String>,
    ) -> SpecResult<Self> {
        if name.trim().is_empty() {
            return Err(RecallSpecError::EmptyLabel);
        }
        if channels.len() > MAX_SCENE_CHANNELS {
            return Err(RecallSpecError::SceneCapacityExceeded {
                count: channels.len(),
                limit: MAX_SCENE_CHANNELS,
            });
        }
        let mut scene = Self {
            scene_id,
            name,
            version,
            description,
            author,
            created_epoch_ms,
            checksum_fnv64: 0,
            channels,
            tags,
        };
        scene.checksum_fnv64 = scene.compute_checksum();
        Ok(scene)
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.scene_id);
        hash = fnv1a_str(hash, &self.name);
        hash = fnv1a_u32(hash, self.version);
        hash = fnv1a_u32(hash, self.channels.len() as u32);
        for (ch_id, target) in &self.channels {
            hash = fnv1a_u32(hash, *ch_id);
            hash = fnv1a_i32(hash, target.gain_db_tenth);
            hash = fnv1a_i32(hash, target.trim_db_tenth);
            hash = fnv1a_byte(hash, target.pad.code_id());
            hash = fnv1a_byte(hash, u8::from(target.phantom_enabled));
            hash = fnv1a_byte(hash, target.polarity.code_id());
            hash = fnv1a_byte(hash, target.impedance.code_id());
            hash = fnv1a_byte(hash, u8::from(target.hpf.enabled));
            hash = fnv1a_u32(hash, target.hpf.frequency_hz);
            hash = fnv1a_byte(hash, target.hpf.slope.code_id());
        }
        hash
    }

    pub fn verify_checksum(&self) -> SpecResult<()> {
        let computed = self.compute_checksum();
        if computed != self.checksum_fnv64 {
            return Err(RecallSpecError::SceneChecksumMismatch {
                scene_id: self.scene_id,
                stored: self.checksum_fnv64,
                computed,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecallChannelDiff {
    pub channel_id: u32,
    pub old_gain_db_tenth: i32,
    pub new_gain_db_tenth: i32,
    pub old_pad: PadAttenuationDb,
    pub new_pad: PadAttenuationDb,
    pub old_phantom_on: bool,
    pub new_phantom_on: bool,
    pub has_changes: bool,
}

impl RecallChannelDiff {
    pub fn between(current: &PreampChannelState, target: &ChannelRecallTarget) -> Self {
        let old_phantom_on = current.phantom.requested_on();
        let has_changes = current.gain_db_tenth != target.gain_db_tenth
            || current.trim_db_tenth != target.trim_db_tenth
            || current.pad != target.pad
            || old_phantom_on != target.phantom_enabled
            || current.polarity != target.polarity
            || current.impedance != target.impedance
            || current.hpf != target.hpf;
        Self {
            channel_id: current.channel_id,
            old_gain_db_tenth: current.gain_db_tenth,
            new_gain_db_tenth: target.gain_db_tenth,
            old_pad: current.pad,
            new_pad: target.pad,
            old_phantom_on,
            new_phantom_on: target.phantom_enabled,
            has_changes,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecallChannelReport {
    pub channel_id: u32,
    pub status: RecallOutcomeStatus,
    pub reasons: Vec<InterlockReason>,
    pub gain_ramp: Option<GainRampSchedule>,
    pub compensation: Option<GainPadCompensationPlan>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecallBatchReport {
    pub scene_id: u64,
    pub mode: RecallMode,
    pub dry_run: bool,
    pub applied_count: usize,
    pub deferred_count: usize,
    pub blocked_count: usize,
    pub clamped_count: usize,
    pub skipped_safe_count: usize,
    pub failed_count: usize,
    pub channel_reports: BTreeMap<u32, RecallChannelReport>,
    pub rail_health: BTreeMap<u32, PowerRailHealth>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecallUndoFrame {
    pub scene_id: u64,
    pub timestamp_ms: u64,
    pub previous_states: BTreeMap<u32, PreampChannelState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub severity: AuditSeverity,
    pub channel_id: Option<u32>,
    pub action: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageBoxCommandKind {
    SetGainDbTenth(i32),
    SetTrimDbTenth(i32),
    SetPad(PadAttenuationDb),
    SetPhantom(bool),
    SetPolarity(PolarityState),
    SetImpedance(ImpedancePreset),
    SetHpf(HighPassFilterSpec),
    SetMute(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageBoxProtocolCommand {
    pub sequence: u64,
    pub bank_id: u32,
    pub channel_id: u32,
    pub kind: StageBoxCommandKind,
    pub frame_checksum: u64,
}

impl StageBoxProtocolCommand {
    pub fn build(sequence: u64, bank_id: u32, channel_id: u32, kind: StageBoxCommandKind) -> Self {
        let mut hash = fnv1a_u32(
            fnv1a_u32(fnv1a_u64(FNV_OFFSET_BASIS, sequence), bank_id),
            channel_id,
        );
        match &kind {
            StageBoxCommandKind::SetGainDbTenth(v) => hash = fnv1a_i32(fnv1a_byte(hash, 1), *v),
            StageBoxCommandKind::SetTrimDbTenth(v) => hash = fnv1a_i32(fnv1a_byte(hash, 2), *v),
            StageBoxCommandKind::SetPad(p) => hash = fnv1a_byte(fnv1a_byte(hash, 3), p.code_id()),
            StageBoxCommandKind::SetPhantom(on) => {
                hash = fnv1a_byte(fnv1a_byte(hash, 4), u8::from(*on));
            }
            StageBoxCommandKind::SetPolarity(pol) => {
                hash = fnv1a_byte(fnv1a_byte(hash, 5), pol.code_id());
            }
            StageBoxCommandKind::SetImpedance(imp) => {
                hash = fnv1a_byte(fnv1a_byte(hash, 6), imp.code_id());
            }
            StageBoxCommandKind::SetHpf(hpf) => {
                hash = fnv1a_byte(hash, 7);
                hash = fnv1a_byte(hash, u8::from(hpf.enabled));
                hash = fnv1a_u32(hash, hpf.frequency_hz);
                hash = fnv1a_byte(hash, hpf.slope.code_id());
            }
            StageBoxCommandKind::SetMute(m) => {
                hash = fnv1a_byte(fnv1a_byte(hash, 8), u8::from(*m));
            }
        }
        Self {
            sequence,
            bank_id,
            channel_id,
            kind,
            frame_checksum: hash,
        }
    }

    pub fn verify_checksum(&self) -> bool {
        Self::build(
            self.sequence,
            self.bank_id,
            self.channel_id,
            self.kind.clone(),
        )
        .frame_checksum
            == self.frame_checksum
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticSummary {
    pub total_channels: usize,
    pub phantom_energized_count: usize,
    pub fault_latched_count: usize,
    pub safe_locked_count: usize,
    pub recall_safe_count: usize,
    pub muted_count: usize,
    pub total_phantom_draw_ma_tenth: u32,
    pub rail_health_map: BTreeMap<u32, PowerRailHealth>,
    pub undo_depth: usize,
    pub scene_count: usize,
}

#[derive(Clone, Debug)]
pub struct PreampRecallController {
    channels: BTreeMap<u32, PreampChannelState>,
    capabilities: BTreeMap<u32, PreampCapabilities>,
    rails: BTreeMap<u32, PhantomRailBudget>,
    scenes: BTreeMap<u64, PreampRecallScene>,
    link_groups: BTreeMap<u32, BTreeSet<u32>>,
    policy: InterlockPolicy,
    audit_log: Vec<AuditEntry>,
    undo_stack: Vec<RecallUndoFrame>,
    next_audit_seq: u64,
    next_cmd_seq: u64,
    max_audit_entries: usize,
    max_undo_depth: usize,
}

impl Default for PreampRecallController {
    fn default() -> Self {
        Self::new(InterlockPolicy::default())
    }
}

impl PreampRecallController {
    pub fn new(policy: InterlockPolicy) -> Self {
        Self {
            channels: BTreeMap::new(),
            capabilities: BTreeMap::new(),
            rails: BTreeMap::new(),
            scenes: BTreeMap::new(),
            link_groups: BTreeMap::new(),
            policy,
            audit_log: Vec::new(),
            undo_stack: Vec::new(),
            next_audit_seq: 1,
            next_cmd_seq: 1,
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }

    pub fn policy(&self) -> &InterlockPolicy {
        &self.policy
    }

    pub fn set_policy(&mut self, policy: InterlockPolicy, timestamp_ms: u64) {
        self.policy = policy;
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            None,
            "更新策略",
            "已应用新安全策略",
        );
    }

    pub fn register_rail(&mut self, rail: PhantomRailBudget) -> SpecResult<()> {
        if self.rails.contains_key(&rail.bank_id) {
            return Err(RecallSpecError::RailAlreadyExists(rail.bank_id));
        }
        self.rails.insert(rail.bank_id, rail);
        Ok(())
    }

    pub fn register_channel(
        &mut self,
        state: PreampChannelState,
        caps: PreampCapabilities,
    ) -> SpecResult<()> {
        caps.validate()?;
        if !self.rails.contains_key(&state.bank_id) {
            return Err(RecallSpecError::RailNotFound(state.bank_id));
        }
        if self.channels.contains_key(&state.channel_id) {
            return Err(RecallSpecError::ChannelAlreadyExists(state.channel_id));
        }
        caps.validate_connector(state.connector)?;
        caps.validate_pad(state.pad)?;
        caps.validate_impedance(state.impedance)?;
        caps.validate_hpf(&state.hpf)?;
        if !(MIN_TRIM_DB_TENTH..=MAX_TRIM_DB_TENTH).contains(&state.trim_db_tenth) {
            return Err(RecallSpecError::TrimOutOfRange {
                value: state.trim_db_tenth,
                min: MIN_TRIM_DB_TENTH,
                max: MAX_TRIM_DB_TENTH,
            });
        }
        let ch_id = state.channel_id;
        self.channels.insert(ch_id, state);
        self.capabilities.insert(ch_id, caps);
        Ok(())
    }

    pub fn channel(&self, channel_id: u32) -> SpecResult<&PreampChannelState> {
        self.channels
            .get(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))
    }

    pub fn capabilities(&self, channel_id: u32) -> SpecResult<&PreampCapabilities> {
        self.capabilities
            .get(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))
    }

    pub fn rail(&self, bank_id: u32) -> SpecResult<&PhantomRailBudget> {
        self.rails
            .get(&bank_id)
            .ok_or(RecallSpecError::RailNotFound(bank_id))
    }

    pub fn scene(&self, scene_id: u64) -> SpecResult<&PreampRecallScene> {
        self.scenes
            .get(&scene_id)
            .ok_or(RecallSpecError::SceneNotFound(scene_id))
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit_log
    }

    pub fn set_link_group(
        &mut self,
        group_id: u32,
        members: BTreeSet<u32>,
        mode: ChannelLinkMode,
        timestamp_ms: u64,
    ) -> SpecResult<()> {
        if members.len() < 2 {
            return Err(RecallSpecError::LinkGroupTooSmall(group_id));
        }
        for &ch_id in &members {
            if let Some(existing) = self.channel(ch_id)?.link_group_id
                && existing != group_id
            {
                return Err(RecallSpecError::DuplicateLinkChannel {
                    group_id: existing,
                    channel_id: ch_id,
                });
            }
        }
        for &ch_id in &members {
            if let Some(ch) = self.channels.get_mut(&ch_id) {
                ch.link_mode = mode;
                ch.link_group_id = Some(group_id);
                ch.revision = ch.revision.saturating_add(1);
            }
        }
        self.link_groups.insert(group_id, members);
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            None,
            "建立联动组",
            mode.label_zh(),
        );
        Ok(())
    }

    pub fn dissolve_link_group(&mut self, group_id: u32, timestamp_ms: u64) -> SpecResult<()> {
        let members = self
            .link_groups
            .remove(&group_id)
            .ok_or(RecallSpecError::LinkGroupNotFound(group_id))?;
        for ch_id in members {
            if let Some(ch) = self.channels.get_mut(&ch_id) {
                ch.link_mode = ChannelLinkMode::Independent;
                ch.link_group_id = None;
                ch.revision = ch.revision.saturating_add(1);
            }
        }
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            None,
            "解除联动组",
            "已解除绑定",
        );
        Ok(())
    }

    pub fn set_mute(&mut self, channel_id: u32, muted: bool, timestamp_ms: u64) -> SpecResult<()> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
        ch.muted = muted;
        ch.revision = ch.revision.saturating_add(1);
        let msg = if muted {
            "已静音"
        } else {
            "已解除静音"
        };
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "静音切换",
            msg,
        );
        Ok(())
    }

    pub fn set_phantom_safe_lock(
        &mut self,
        channel_id: u32,
        locked: bool,
        timestamp_ms: u64,
    ) -> SpecResult<()> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
        ch.phantom_safe_lock = locked;
        ch.revision = ch.revision.saturating_add(1);
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "幻象锁变更",
            "状态已更新",
        );
        Ok(())
    }

    pub fn set_recall_safe(
        &mut self,
        channel_id: u32,
        locked: bool,
        timestamp_ms: u64,
    ) -> SpecResult<()> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
        ch.recall_safe = locked;
        ch.revision = ch.revision.saturating_add(1);
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "召回锁变更",
            "状态已更新",
        );
        Ok(())
    }

    pub fn confirm_phantom_unknown_mic(
        &mut self,
        channel_id: u32,
        confirmed: bool,
        timestamp_ms: u64,
    ) -> SpecResult<()> {
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
        ch.phantom_confirmed = confirmed;
        ch.revision = ch.revision.saturating_add(1);
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Warning,
            Some(channel_id),
            "未知话筒确认",
            "已更新",
        );
        Ok(())
    }

    pub fn update_microphone_class(
        &mut self,
        channel_id: u32,
        new_class: MicrophoneClass,
        timestamp_ms: u64,
    ) -> SpecResult<bool> {
        let (bank_id, was_on, old_draw) = {
            let ch = self
                .channels
                .get_mut(&channel_id)
                .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
            let prev = (
                ch.bank_id,
                ch.phantom.is_energized(),
                ch.estimated_draw_ma_tenth,
            );
            ch.mic_class = new_class;
            ch.estimated_draw_ma_tenth = new_class.typical_draw_ma_tenth();
            ch.phantom_confirmed = false;
            ch.revision = ch.revision.saturating_add(1);
            prev
        };
        if was_on
            && self.policy.block_passive_ribbon
            && new_class.phantom_safety_level() == PhantomSafetyLevel::Blocked
        {
            if let Some(ch) = self.channels.get_mut(&channel_id) {
                ch.phantom = PhantomPowerState::InterlockLocked;
                ch.muted = true;
            }
            if let Some(rail) = self.rails.get_mut(&bank_id) {
                rail.release(channel_id, old_draw);
            }
            self.record_audit(
                timestamp_ms,
                AuditSeverity::Critical,
                Some(channel_id),
                "联锁紧急断电",
                new_class.label_zh(),
            );
            return Ok(true);
        }
        Ok(false)
    }

    pub fn set_gain(
        &mut self,
        channel_id: u32,
        target_gain_db_tenth: i32,
        propagate_link: bool,
        timestamp_ms: u64,
    ) -> SpecResult<GainRampSchedule> {
        let caps = self.capabilities(channel_id)?.clone();
        let (old_gain, link_group_id) = {
            let ch = self.channel(channel_id)?;
            (ch.gain_db_tenth, ch.link_group_id)
        };
        let (quantized, clamped) = caps.clamp_and_quantize_gain(target_gain_db_tenth);
        let schedule =
            build_gain_ramp_schedule(channel_id, old_gain, quantized, caps.gain_ramp_ms, &caps)?;
        if (quantized - old_gain).abs() > self.policy.max_single_step_gain_jump_db_tenth {
            self.record_audit(
                timestamp_ms,
                AuditSeverity::Warning,
                Some(channel_id),
                "大跨度增益跳变",
                "已生成斜坡",
            );
        }
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.gain_db_tenth = quantized;
            ch.revision = ch.revision.saturating_add(1);
        }
        if propagate_link && let Some(gid) = link_group_id {
            let members = self.link_groups.get(&gid).cloned().unwrap_or_default();
            for peer_id in members {
                if peer_id != channel_id
                    && let (Some(peer_caps), Some(peer_ch)) = (
                        self.capabilities.get(&peer_id),
                        self.channels.get_mut(&peer_id),
                    )
                {
                    let (peer_q, _) = peer_caps.clamp_and_quantize_gain(quantized);
                    peer_ch.gain_db_tenth = peer_q;
                    peer_ch.revision = peer_ch.revision.saturating_add(1);
                }
            }
        }
        let sev = if clamped {
            AuditSeverity::Warning
        } else {
            AuditSeverity::Info
        };
        self.record_audit(timestamp_ms, sev, Some(channel_id), "增益设置", "已更新");
        Ok(schedule)
    }

    pub fn set_pad(
        &mut self,
        channel_id: u32,
        target_pad: PadAttenuationDb,
        preserve_unity: Option<bool>,
        timestamp_ms: u64,
    ) -> SpecResult<GainPadCompensationPlan> {
        let caps = self.capabilities(channel_id)?.clone();
        caps.validate_pad(target_pad)?;
        let (prev_gain, prev_pad, muted) = {
            let ch = self.channel(channel_id)?;
            (ch.gain_db_tenth, ch.pad, ch.muted)
        };
        if self.policy.require_mute_on_pad_toggle && prev_pad != target_pad && !muted {
            return Err(RecallSpecError::MuteRequiredBeforeSwitch(channel_id));
        }
        let keep_unity = preserve_unity.unwrap_or(self.policy.preserve_unity_on_manual_pad);
        let plan = compute_gain_pad_compensation(prev_gain, prev_pad, prev_gain, target_pad, &caps);
        if let Some(ch) = self.channels.get_mut(&channel_id) {
            ch.pad = target_pad;
            if keep_unity {
                ch.gain_db_tenth = plan.target_gain_db_tenth;
                ch.trim_db_tenth = plan.digital_trim_compensation_db_tenth;
            }
            ch.revision = ch.revision.saturating_add(1);
        }
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "Pad 切换",
            target_pad.label_zh(),
        );
        Ok(plan)
    }

    pub fn request_phantom_power(
        &mut self,
        channel_id: u32,
        enable: bool,
        timestamp_ms: u64,
    ) -> SpecResult<PhantomPowerState> {
        let ch = self.channel(channel_id)?.clone();
        let caps = self.capabilities(channel_id)?.clone();
        if enable {
            let decision =
                evaluate_phantom_enable(&ch, &caps, self.rail(ch.bank_id)?, &self.policy);
            if decision.requires_confirmation && decision.reasons.is_empty() {
                return Err(RecallSpecError::PhantomConfirmationRequired(channel_id));
            }
            if !decision.allowed {
                self.record_audit(
                    timestamp_ms,
                    AuditSeverity::Critical,
                    Some(channel_id),
                    "48V 被拦截",
                    "触发安全联锁",
                );
                return Err(RecallSpecError::PhantomInterlockBlocked {
                    channel_id,
                    reasons: decision.reasons,
                });
            }
            if !caps.supports_phantom_48v {
                return Err(RecallSpecError::PhantomNotSupported(channel_id));
            }
            if let Some(rail) = self.rails.get_mut(&ch.bank_id) {
                rail.allocate(channel_id, ch.estimated_draw_ma_tenth)?;
            }
            if let Some(target_ch) = self.channels.get_mut(&channel_id) {
                target_ch.phantom = PhantomPowerState::RampingUp;
                target_ch.revision = target_ch.revision.saturating_add(1);
            }
            Ok(PhantomPowerState::RampingUp)
        } else {
            let decision = evaluate_phantom_disable(&ch, &self.policy);
            if !decision.allowed {
                return Err(RecallSpecError::PhantomInterlockBlocked {
                    channel_id,
                    reasons: decision.reasons,
                });
            }
            let target_ch = self
                .channels
                .get_mut(&channel_id)
                .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
            target_ch.phantom = if target_ch.phantom == PhantomPowerState::Off {
                PhantomPowerState::Off
            } else {
                PhantomPowerState::RampingDown
            };
            target_ch.revision = target_ch.revision.saturating_add(1);
            Ok(target_ch.phantom)
        }
    }

    pub fn advance_phantom_ramp_complete(
        &mut self,
        channel_id: u32,
        timestamp_ms: u64,
    ) -> SpecResult<PhantomPowerState> {
        let (bank_id, draw, new_state) = {
            let ch = self
                .channels
                .get_mut(&channel_id)
                .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
            let next = match ch.phantom {
                PhantomPowerState::RampingUp => PhantomPowerState::On,
                PhantomPowerState::RampingDown => PhantomPowerState::Off,
                other => other,
            };
            ch.phantom = next;
            ch.revision = ch.revision.saturating_add(1);
            (ch.bank_id, ch.estimated_draw_ma_tenth, next)
        };
        if new_state == PhantomPowerState::Off
            && let Some(rail) = self.rails.get_mut(&bank_id)
        {
            rail.release(channel_id, draw);
        }
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "48V 斜坡完成",
            new_state.label_zh(),
        );
        Ok(new_state)
    }

    pub fn update_rail_voltage(
        &mut self,
        bank_id: u32,
        voltage_mv: u32,
        timestamp_ms: u64,
    ) -> SpecResult<PowerRailHealth> {
        let health = {
            let rail = self
                .rails
                .get_mut(&bank_id)
                .ok_or(RecallSpecError::RailNotFound(bank_id))?;
            rail.measured_voltage_mv = voltage_mv;
            rail.health_status()
        };
        if matches!(
            health,
            PowerRailHealth::BrownoutTrip | PowerRailHealth::OvercurrentTrip
        ) {
            let affected: Vec<(u32, u32)> = self
                .channels
                .values()
                .filter(|c| c.bank_id == bank_id && c.phantom.is_energized())
                .map(|c| (c.channel_id, c.estimated_draw_ma_tenth))
                .collect();
            for (ch_id, draw) in affected {
                if let Some(ch) = self.channels.get_mut(&ch_id) {
                    ch.phantom = PhantomPowerState::FaultLatched;
                    ch.muted = true;
                }
                if let Some(rail) = self.rails.get_mut(&bank_id) {
                    rail.release(ch_id, draw);
                }
            }
            self.record_audit(
                timestamp_ms,
                AuditSeverity::Critical,
                None,
                "母线故障保护",
                health.label_zh(),
            );
        }
        Ok(health)
    }

    pub fn clear_channel_fault(&mut self, channel_id: u32, timestamp_ms: u64) -> SpecResult<()> {
        let bank_id = self.channel(channel_id)?.bank_id;
        let rail = self.rail(bank_id)?;
        if matches!(
            rail.health_status(),
            PowerRailHealth::BrownoutTrip | PowerRailHealth::OvercurrentTrip
        ) {
            return Err(RecallSpecError::PhantomRailVoltageFault {
                bank_id,
                voltage_mv: rail.measured_voltage_mv,
            });
        }
        let ch = self
            .channels
            .get_mut(&channel_id)
            .ok_or(RecallSpecError::ChannelNotFound(channel_id))?;
        if matches!(
            ch.phantom,
            PhantomPowerState::FaultLatched | PhantomPowerState::InterlockLocked
        ) {
            ch.phantom = PhantomPowerState::Off;
            ch.revision = ch.revision.saturating_add(1);
        }
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Info,
            Some(channel_id),
            "清除故障锁存",
            "已恢复",
        );
        Ok(())
    }

    pub fn capture_scene(
        &mut self,
        scene_id: u64,
        name: String,
        version: u32,
        description: String,
        author: String,
        timestamp_ms: u64,
        tags: BTreeSet<String>,
    ) -> SpecResult<PreampRecallScene> {
        if self.scenes.contains_key(&scene_id) {
            return Err(RecallSpecError::SceneAlreadyExists(scene_id));
        }
        let channels = self
            .channels
            .iter()
            .map(|(id, ch)| (*id, ch.to_recall_target()))
            .collect();
        let scene = PreampRecallScene::new(
            scene_id,
            name,
            version,
            description,
            author,
            timestamp_ms,
            channels,
            tags,
        )?;
        self.scenes.insert(scene_id, scene.clone());
        Ok(scene)
    }

    pub fn diff_scene(&self, scene_id: u64) -> SpecResult<BTreeMap<u32, RecallChannelDiff>> {
        let scene = self.scene(scene_id)?;
        scene.verify_checksum()?;
        Ok(scene
            .channels
            .iter()
            .filter_map(|(id, t)| {
                self.channels
                    .get(id)
                    .map(|c| (*id, RecallChannelDiff::between(c, t)))
            })
            .collect())
    }

    pub fn apply_scene(
        &mut self,
        scene_id: u64,
        mode: RecallMode,
        scope: SceneScopeFilter,
        dry_run: bool,
        timestamp_ms: u64,
    ) -> SpecResult<RecallBatchReport> {
        let scene = self.scene(scene_id)?.clone();
        scene.verify_checksum()?;
        let mut undo_prev = BTreeMap::new();
        let mut reports = BTreeMap::new();
        let (mut applied_count, mut deferred_count, mut blocked_count) = (0, 0, 0);
        let (mut clamped_count, mut skipped_safe_count, mut failed_count) = (0, 0, 0);

        for (&ch_id, target) in &scene.channels {
            if let SceneScopeFilter::SelectedChannels(ref set) = scope
                && !set.contains(&ch_id)
            {
                continue;
            }
            let (current, caps) = match (self.channels.get(&ch_id), self.capabilities.get(&ch_id)) {
                (Some(c), Some(k)) => (c.clone(), k.clone()),
                _ => {
                    failed_count += 1;
                    reports.insert(
                        ch_id,
                        RecallChannelReport {
                            channel_id: ch_id,
                            status: RecallOutcomeStatus::FailedValidation,
                            reasons: Vec::new(),
                            gain_ramp: None,
                            compensation: None,
                        },
                    );
                    continue;
                }
            };
            let enforce_safe = self.policy.strict_recall_safe_enforcement
                || mode == RecallMode::SafeRecallProtected
                || matches!(scope, SceneScopeFilter::ExcludingSafeLocked);
            if enforce_safe && current.recall_safe {
                skipped_safe_count += 1;
                reports.insert(
                    ch_id,
                    RecallChannelReport {
                        channel_id: ch_id,
                        status: RecallOutcomeStatus::BlockedBySafeFlag,
                        reasons: vec![InterlockReason::SafeLockEngaged],
                        gain_ramp: None,
                        compensation: None,
                    },
                );
                continue;
            }
            if mode == RecallMode::WaitForMute && !current.muted {
                deferred_count += 1;
                reports.insert(
                    ch_id,
                    RecallChannelReport {
                        channel_id: ch_id,
                        status: RecallOutcomeStatus::DeferredForMute,
                        reasons: vec![InterlockReason::MuteRequiredBeforeSwitch],
                        gain_ramp: None,
                        compensation: None,
                    },
                );
                continue;
            }
            let apply_gp = !matches!(scope, SceneScopeFilter::PhantomOnly);
            let apply_ph = !matches!(scope, SceneScopeFilter::GainAndPadOnly);
            if apply_gp
                && (caps.validate_pad(target.pad).is_err()
                    || caps.validate_impedance(target.impedance).is_err()
                    || caps.validate_hpf(&target.hpf).is_err())
            {
                failed_count += 1;
                reports.insert(
                    ch_id,
                    RecallChannelReport {
                        channel_id: ch_id,
                        status: RecallOutcomeStatus::FailedValidation,
                        reasons: Vec::new(),
                        gain_ramp: None,
                        compensation: None,
                    },
                );
                continue;
            }
            if apply_ph && current.phantom.requested_on() != target.phantom_enabled {
                let dec = if target.phantom_enabled {
                    evaluate_phantom_enable(
                        &current,
                        &caps,
                        self.rail(current.bank_id)?,
                        &self.policy,
                    )
                } else {
                    evaluate_phantom_disable(&current, &self.policy)
                };
                if !dec.allowed {
                    blocked_count += 1;
                    reports.insert(
                        ch_id,
                        RecallChannelReport {
                            channel_id: ch_id,
                            status: RecallOutcomeStatus::BlockedByInterlock,
                            reasons: dec.reasons,
                            gain_ramp: None,
                            compensation: None,
                        },
                    );
                    continue;
                }
            }
            let (q_gain, clamped) = caps.clamp_and_quantize_gain(target.gain_db_tenth);
            let status = if apply_gp && clamped {
                clamped_count += 1;
                RecallOutcomeStatus::ClampedToRange
            } else {
                RecallOutcomeStatus::Applied
            };
            let gain_ramp = if apply_gp && mode == RecallMode::CrossfadeRamp {
                build_gain_ramp_schedule(
                    ch_id,
                    current.gain_db_tenth,
                    q_gain,
                    caps.gain_ramp_ms,
                    &caps,
                )
                .ok()
            } else {
                None
            };
            let compensation = if apply_gp && current.pad != target.pad {
                Some(compute_gain_pad_compensation(
                    current.gain_db_tenth,
                    current.pad,
                    q_gain,
                    target.pad,
                    &caps,
                ))
            } else {
                None
            };
            if !dry_run {
                undo_prev.insert(ch_id, current.clone());
                if apply_ph && current.phantom.requested_on() != target.phantom_enabled {
                    if target.phantom_enabled {
                        if let Some(rail) = self.rails.get_mut(&current.bank_id) {
                            rail.allocate(ch_id, current.estimated_draw_ma_tenth)?;
                        }
                        if let Some(ch_m) = self.channels.get_mut(&ch_id) {
                            ch_m.phantom = PhantomPowerState::RampingUp;
                        }
                    } else if let Some(ch_m) = self.channels.get_mut(&ch_id) {
                        ch_m.phantom = PhantomPowerState::RampingDown;
                    }
                }
                if let Some(ch_m) = self.channels.get_mut(&ch_id) {
                    if apply_gp {
                        ch_m.gain_db_tenth = q_gain;
                        ch_m.trim_db_tenth = target
                            .trim_db_tenth
                            .clamp(MIN_TRIM_DB_TENTH, MAX_TRIM_DB_TENTH);
                        ch_m.pad = target.pad;
                        ch_m.polarity = target.polarity;
                        ch_m.impedance = target.impedance;
                        ch_m.hpf = target.hpf.clone();
                    }
                    ch_m.revision = ch_m.revision.saturating_add(1);
                }
            }
            applied_count += 1;
            reports.insert(
                ch_id,
                RecallChannelReport {
                    channel_id: ch_id,
                    status,
                    reasons: Vec::new(),
                    gain_ramp,
                    compensation,
                },
            );
        }
        if !dry_run && !undo_prev.is_empty() {
            if self.undo_stack.len() >= self.max_undo_depth {
                self.undo_stack.remove(0);
            }
            self.undo_stack.push(RecallUndoFrame {
                scene_id,
                timestamp_ms,
                previous_states: undo_prev,
            });
            self.record_audit(
                timestamp_ms,
                AuditSeverity::Info,
                None,
                "应用场景",
                mode.label_zh(),
            );
        }
        let rail_health = self
            .rails
            .iter()
            .map(|(k, v)| (*k, v.health_status()))
            .collect();
        Ok(RecallBatchReport {
            scene_id,
            mode,
            dry_run,
            applied_count,
            deferred_count,
            blocked_count,
            clamped_count,
            skipped_safe_count,
            failed_count,
            channel_reports: reports,
            rail_health,
        })
    }

    pub fn undo_last_recall(&mut self, timestamp_ms: u64) -> SpecResult<u64> {
        let frame = self
            .undo_stack
            .pop()
            .ok_or(RecallSpecError::EmptyUndoStack)?;
        for (ch_id, prev) in frame.previous_states {
            let (cur_draw, cur_on) = self
                .channels
                .get(&ch_id)
                .map(|c| (c.estimated_draw_ma_tenth, c.phantom.is_energized()))
                .unwrap_or((0, false));
            if let Some(rail) = self.rails.get_mut(&prev.bank_id) {
                if cur_on && !prev.phantom.is_energized() {
                    rail.release(ch_id, cur_draw);
                } else if !cur_on && prev.phantom.is_energized() {
                    let _ = rail.allocate(ch_id, prev.estimated_draw_ma_tenth);
                }
            }
            self.channels.insert(ch_id, prev);
        }
        self.record_audit(
            timestamp_ms,
            AuditSeverity::Warning,
            None,
            "撤销召回",
            "已回滚批次",
        );
        Ok(frame.scene_id)
    }

    pub fn export_stagebox_commands(
        &mut self,
        channel_id: u32,
    ) -> SpecResult<Vec<StageBoxProtocolCommand>> {
        let ch = self.channel(channel_id)?.clone();
        let kinds = [
            StageBoxCommandKind::SetMute(ch.muted),
            StageBoxCommandKind::SetPad(ch.pad),
            StageBoxCommandKind::SetGainDbTenth(ch.gain_db_tenth),
            StageBoxCommandKind::SetTrimDbTenth(ch.trim_db_tenth),
            StageBoxCommandKind::SetPolarity(ch.polarity),
            StageBoxCommandKind::SetImpedance(ch.impedance),
            StageBoxCommandKind::SetHpf(ch.hpf.clone()),
            StageBoxCommandKind::SetPhantom(ch.phantom.requested_on()),
        ];
        let mut cmds = Vec::with_capacity(kinds.len());
        for kind in kinds {
            let seq = self.next_cmd_seq;
            self.next_cmd_seq = self.next_cmd_seq.saturating_add(1);
            cmds.push(StageBoxProtocolCommand::build(
                seq,
                ch.bank_id,
                ch.channel_id,
                kind,
            ));
        }
        Ok(cmds)
    }

    pub fn diagnostic_summary(&self) -> DiagnosticSummary {
        let mut phantom_energized_count = 0;
        let mut fault_latched_count = 0;
        let mut safe_locked_count = 0;
        let mut recall_safe_count = 0;
        let mut muted_count = 0;
        for ch in self.channels.values() {
            if ch.phantom.is_energized() {
                phantom_energized_count += 1;
            }
            if matches!(
                ch.phantom,
                PhantomPowerState::FaultLatched | PhantomPowerState::InterlockLocked
            ) {
                fault_latched_count += 1;
            }
            if ch.phantom_safe_lock {
                safe_locked_count += 1;
            }
            if ch.recall_safe {
                recall_safe_count += 1;
            }
            if ch.muted {
                muted_count += 1;
            }
        }
        DiagnosticSummary {
            total_channels: self.channels.len(),
            phantom_energized_count,
            fault_latched_count,
            safe_locked_count,
            recall_safe_count,
            muted_count,
            total_phantom_draw_ma_tenth: self.rails.values().map(|r| r.active_draw_ma_tenth).sum(),
            rail_health_map: self
                .rails
                .iter()
                .map(|(k, v)| (*k, v.health_status()))
                .collect(),
            undo_depth: self.undo_stack.len(),
            scene_count: self.scenes.len(),
        }
    }

    pub fn verify_invariants(&self) -> SpecResult<()> {
        for (&ch_id, ch) in &self.channels {
            if ch.channel_id != ch_id {
                return Err(RecallSpecError::StateInvariantViolation(
                    "通道编号不一致".to_string(),
                ));
            }
            if !self.rails.contains_key(&ch.bank_id) {
                return Err(RecallSpecError::StateInvariantViolation(
                    "母线引用无效".to_string(),
                ));
            }
            let caps = self.capabilities(ch_id)?;
            if ch.gain_db_tenth < caps.min_gain_db_tenth
                || ch.gain_db_tenth > caps.max_gain_db_tenth
            {
                return Err(RecallSpecError::StateInvariantViolation(
                    "增益越界".to_string(),
                ));
            }
        }
        for rail in self.rails.values() {
            if rail.active_draw_ma_tenth > rail.max_total_current_ma_tenth {
                return Err(RecallSpecError::StateInvariantViolation(
                    "母线电流超限".to_string(),
                ));
            }
        }
        Ok(())
    }

    fn record_audit(
        &mut self,
        timestamp_ms: u64,
        severity: AuditSeverity,
        channel_id: Option<u32>,
        action: &str,
        detail: &str,
    ) {
        let entry = AuditEntry {
            sequence: self.next_audit_seq,
            timestamp_ms,
            severity,
            channel_id,
            action: action.to_string(),
            detail: detail.to_string(),
        };
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= self.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }
}
