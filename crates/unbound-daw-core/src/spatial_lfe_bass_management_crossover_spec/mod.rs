use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::{PI, SQRT_2};
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const DEFAULT_CROSSOVER_HZ: f64 = 80.0;
const LFE_BRICKWALL_LPF_HZ: f64 = 120.0;
const LFE_CALIBRATION_GAIN_DB: f64 = 10.0;
const LR4_SLOPE_DB_PER_OCT: f64 = 24.0;
const MAX_SUB_HEADROOM_CEILING_DBFS: f64 = -0.1;
const MIN_SUB_HEADROOM_CEILING_DBFS: f64 = -24.0;
const DEFAULT_SUB_CEILING_DBFS: f64 = -1.0;
const DEFAULT_SAFETY_MARGIN_DB: f64 = 1.0;
const MIN_SAFETY_MARGIN_DB: f64 = 0.0;
const MAX_SAFETY_MARGIN_DB: f64 = 12.0;
const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
const COHERENT_PHASE_TOLERANCE_DEG: f64 = 15.0;
const CANCELLATION_WARNING_DEG: f64 = 90.0;
const POLARITY_INVERTED_THRESHOLD_DEG: f64 = 150.0;
const MAX_GROUP_DELAY_MISMATCH_MS: f64 = 5.0;
const MAX_TIME_ALIGNMENT_DELAY_MS: f64 = 100.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_LFE_FILTER_ORDER: u8 = 4;
const MAX_LFE_FILTER_ORDER: u8 = 8;
const MIN_ATTENUATION_AT_DOUBLE_LPF_DB: f64 = 24.0;
const LINEAR_EPSILON: f64 = 1.0e-12;
const FLOOR_DB: f64 = -240.0;
const MAX_REFERENCE_SIGNAL_DBFS: f64 = 0.0;
const MIN_REFERENCE_SIGNAL_DBFS: f64 = -60.0;
const DEFAULT_REFERENCE_SIGNAL_DBFS: f64 = -20.0;
const ITU_HEADROOM_RESERVE_DB: f64 = 3.0;
const DOUBLE_BASS_EXTRA_SUM_DB: f64 = 3.0;
const MAX_BATCH_PROFILES: usize = 64;
const DEFAULT_HYBRID_COHERENCE_WEIGHT: f64 = 0.5;
const MIN_PHASE_TEST_HZ: f64 = 20.0;
const MAX_PHASE_TEST_HZ: f64 = 200.0;

pub fn min_crossover_hz() -> f64 {
    MIN_CROSSOVER_HZ
}

pub fn max_crossover_hz() -> f64 {
    MAX_CROSSOVER_HZ
}

pub fn default_crossover_hz() -> f64 {
    DEFAULT_CROSSOVER_HZ
}

pub fn lfe_brickwall_lpf_hz() -> f64 {
    LFE_BRICKWALL_LPF_HZ
}

pub fn lfe_calibration_gain_db() -> f64 {
    LFE_CALIBRATION_GAIN_DB
}

pub fn lr4_slope_db_per_oct() -> f64 {
    LR4_SLOPE_DB_PER_OCT
}

pub fn max_sub_headroom_ceiling_dbfs() -> f64 {
    MAX_SUB_HEADROOM_CEILING_DBFS
}

pub fn min_sample_rate_hz() -> u32 {
    MIN_SAMPLE_RATE_HZ
}

pub fn max_sample_rate_hz() -> u32 {
    MAX_SAMPLE_RATE_HZ
}

pub fn coherent_phase_tolerance_deg() -> f64 {
    COHERENT_PHASE_TOLERANCE_DEG
}

pub fn max_group_delay_mismatch_ms() -> f64 {
    MAX_GROUP_DELAY_MISMATCH_MS
}

#[derive(Debug, Clone, PartialEq)]
pub enum BassManagementError {
    InvalidProfileName,
    InvalidSampleRate(u32),
    InvalidCrossoverFrequency {
        channel: Option<ChannelRole>,
        freq_hz: f64,
    },
    InvalidLfeCutoffFrequency(f64),
    InvalidLfeFilterOrder(u8),
    InvalidCalibrationGain {
        mode: LfeCalibrationMode,
        gain_db: f64,
    },
    InvalidTrimDb {
        channel: Option<ChannelRole>,
        trim_db: f64,
    },
    InvalidDelayMs {
        channel: Option<ChannelRole>,
        delay_ms: f64,
    },
    InvalidCeilingDbfs(f64),
    InvalidSafetyMarginDb(f64),
    InvalidReferenceSignalDbfs(f64),
    InvalidPhaseDegrees(f64),
    InvalidTestFrequency(f64),
    InvalidCoherenceWeight(f64),
    MissingChannelConfig(ChannelRole),
    UnexpectedChannelForLayout {
        layout: SpeakerLayout,
        channel: ChannelRole,
    },
    DuplicateProfileName(String),
    ProfileNotFound(String),
    RegistryCapacityExceeded(usize),
    NonFiniteNumericInput(String),
    InvalidFilterDenominator,
    LfeCannotBeSmall,
}

impl fmt::Display for BassManagementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProfileName => write!(f, "低音管理配置名称不能为空或仅包含空白字符"),
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率 {sr}Hz 超出规范范围（允许 {MIN_SAMPLE_RATE_HZ}Hz–{MAX_SAMPLE_RATE_HZ}Hz）"
                )
            }
            Self::InvalidCrossoverFrequency { channel, freq_hz } => match channel {
                Some(ch) => write!(
                    f,
                    "声道 {} 分频点 {freq_hz:.2}Hz 超出 Linkwitz-Riley 四阶允许范围（{MIN_CROSSOVER_HZ:.0}–{MAX_CROSSOVER_HZ:.0}Hz）",
                    ch.code()
                ),
                None => write!(
                    f,
                    "全局分频点 {freq_hz:.2}Hz 超出 Linkwitz-Riley 四阶允许范围（{MIN_CROSSOVER_HZ:.0}–{MAX_CROSSOVER_HZ:.0}Hz）"
                ),
            },
            Self::InvalidLfeCutoffFrequency(hz) => {
                write!(
                    f,
                    "LFE 低通截止频率 {hz:.2}Hz 违反 120Hz 砖墙约束（必须大于 0 且不超过 {LFE_BRICKWALL_LPF_HZ:.0}Hz）"
                )
            }
            Self::InvalidLfeFilterOrder(order) => {
                write!(
                    f,
                    "LFE 低通滤波器阶数 {order} 不合法（需为 {MIN_LFE_FILTER_ORDER}–{MAX_LFE_FILTER_ORDER} 阶的偶数）"
                )
            }
            Self::InvalidCalibrationGain { mode, gain_db } => {
                write!(
                    f,
                    "LFE 校准模式 {} 对应的带内偏置增益 {gain_db:.2}dB 不合法",
                    mode.display_name_zh()
                )
            }
            Self::InvalidTrimDb { channel, trim_db } => match channel {
                Some(ch) => write!(
                    f,
                    "声道 {} 增益微调 {trim_db:.2}dB 超出范围（{MIN_TRIM_DB:.1}dB 至 {MAX_TRIM_DB:.1}dB）",
                    ch.code()
                ),
                None => write!(
                    f,
                    "总线增益微调 {trim_db:.2}dB 超出范围（{MIN_TRIM_DB:.1}dB 至 {MAX_TRIM_DB:.1}dB）"
                ),
            },
            Self::InvalidDelayMs { channel, delay_ms } => match channel {
                Some(ch) => write!(
                    f,
                    "声道 {} 时间对齐延迟 {delay_ms:.2}ms 超出范围（0.0–{MAX_TIME_ALIGNMENT_DELAY_MS:.0}ms）",
                    ch.code()
                ),
                None => write!(
                    f,
                    "超低音或 LFE 时间对齐延迟 {delay_ms:.2}ms 超出范围（0.0–{MAX_TIME_ALIGNMENT_DELAY_MS:.0}ms）"
                ),
            },
            Self::InvalidCeilingDbfs(ceiling) => {
                write!(
                    f,
                    "超低音输出上限 {ceiling:.2}dBFS 超出范围（{MIN_SUB_HEADROOM_CEILING_DBFS:.1} 至 {MAX_SUB_HEADROOM_CEILING_DBFS:.1}dBFS）"
                )
            }
            Self::InvalidSafetyMarginDb(margin) => {
                write!(
                    f,
                    "过载安全余量 {margin:.2}dB 超出范围（{MIN_SAFETY_MARGIN_DB:.1}–{MAX_SAFETY_MARGIN_DB:.1}dB）"
                )
            }
            Self::InvalidReferenceSignalDbfs(level) => {
                write!(
                    f,
                    "参考测试电平 {level:.2}dBFS 超出范围（{MIN_REFERENCE_SIGNAL_DBFS:.1} 至 {MAX_REFERENCE_SIGNAL_DBFS:.1}dBFS）"
                )
            }
            Self::InvalidPhaseDegrees(deg) => {
                write!(f, "相位偏移 {deg:.2}° 不是有效数值")
            }
            Self::InvalidTestFrequency(freq) => {
                write!(
                    f,
                    "分析频率 {freq:.2}Hz 必须为大于 0 且低于奈奎斯特频率的有限数值"
                )
            }
            Self::InvalidCoherenceWeight(w) => {
                write!(f, "混合求和相干权重 {w:.3} 超出范围（0.0–1.0）")
            }
            Self::MissingChannelConfig(ch) => {
                write!(
                    f,
                    "布局缺少必需声道 {}（{}）的低音管理配置",
                    ch.code(),
                    ch.display_name_zh()
                )
            }
            Self::UnexpectedChannelForLayout { layout, channel } => {
                write!(
                    f,
                    "声道 {} 不属于 {} 布局定义",
                    channel.code(),
                    layout.display_name_zh()
                )
            }
            Self::DuplicateProfileName(name) => {
                write!(f, "低音管理配置名称 '{name}' 已存在，不能重复注册")
            }
            Self::ProfileNotFound(name) => {
                write!(f, "未找到名为 '{name}' 的低音管理配置")
            }
            Self::RegistryCapacityExceeded(max) => {
                write!(f, "配置注册表已达最大容量上限 {max} 项")
            }
            Self::NonFiniteNumericInput(label) => {
                write!(f, "参数 '{label}' 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidFilterDenominator => {
                write!(f, "双二阶滤波器归一化分母异常，无法构建有效系数")
            }
            Self::LfeCannotBeSmall => {
                write!(f, "LFE 专用低频声道不能设为 Small 分频模式")
            }
        }
    }
}

impl Error for BassManagementError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    SideLeft,
    SideRight,
    RearLeft,
    RearRight,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
}

impl ChannelRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::FrontLeft => "L",
            Self::FrontRight => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::SideLeft => "Ls",
            Self::SideRight => "Rs",
            Self::RearLeft => "Lrs",
            Self::RearRight => "Rrs",
            Self::TopFrontLeft => "Ltf",
            Self::TopFrontRight => "Rtf",
            Self::TopRearLeft => "Ltr",
            Self::TopRearRight => "Rtr",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::FrontLeft => "左前置",
            Self::FrontRight => "右前置",
            Self::Center => "中置",
            Self::Lfe => "低频效果",
            Self::SideLeft => "左侧环绕",
            Self::SideRight => "右侧环绕",
            Self::RearLeft => "左后环绕",
            Self::RearRight => "右后环绕",
            Self::TopFrontLeft => "左前天空",
            Self::TopFrontRight => "右前天空",
            Self::TopRearLeft => "左后天空",
            Self::TopRearRight => "右后天空",
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_front(self) -> bool {
        matches!(self, Self::FrontLeft | Self::FrontRight | Self::Center)
    }

    pub fn is_surround(self) -> bool {
        matches!(
            self,
            Self::SideLeft | Self::SideRight | Self::RearLeft | Self::RearRight
        )
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopRearLeft | Self::TopRearRight
        )
    }

    pub fn default_speaker_size(self) -> SpeakerSize {
        match self {
            Self::FrontLeft | Self::FrontRight | Self::Center => SpeakerSize::Small,
            Self::Lfe => SpeakerSize::Large,
            Self::SideLeft | Self::SideRight | Self::RearLeft | Self::RearRight => {
                SpeakerSize::Small
            }
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopRearLeft | Self::TopRearRight => {
                SpeakerSize::Small
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayout {
    Surround51,
    Surround71,
    Atmos714,
}

impl SpeakerLayout {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 杜比全景声",
        }
    }

    pub fn channel_order(self) -> &'static [ChannelRole] {
        match self {
            Self::Surround51 => &[
                ChannelRole::FrontLeft,
                ChannelRole::FrontRight,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::SideLeft,
                ChannelRole::SideRight,
            ],
            Self::Surround71 => &[
                ChannelRole::FrontLeft,
                ChannelRole::FrontRight,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::SideLeft,
                ChannelRole::SideRight,
                ChannelRole::RearLeft,
                ChannelRole::RearRight,
            ],
            Self::Atmos714 => &[
                ChannelRole::FrontLeft,
                ChannelRole::FrontRight,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::SideLeft,
                ChannelRole::SideRight,
                ChannelRole::RearLeft,
                ChannelRole::RearRight,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
        }
    }

    pub fn total_channel_count(self) -> usize {
        self.channel_order().len()
    }

    pub fn non_lfe_channels(self) -> Vec<ChannelRole> {
        self.channel_order()
            .iter()
            .copied()
            .filter(|ch| !ch.is_lfe())
            .collect()
    }

    pub fn contains_channel(self, role: ChannelRole) -> bool {
        self.channel_order().contains(&role)
    }

    pub fn has_height_channels(self) -> bool {
        matches!(self, Self::Atmos714)
    }

    pub fn nominal_headroom_reserve_db(self) -> f64 {
        match self {
            Self::Surround51 => ITU_HEADROOM_RESERVE_DB,
            Self::Surround71 => ITU_HEADROOM_RESERVE_DB + 1.0,
            Self::Atmos714 => ITU_HEADROOM_RESERVE_DB + 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerSize {
    Large,
    Small,
}

impl SpeakerSize {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Large => "大箱（全频直通）",
            Self::Small => "小箱（分频至超低音）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossoverTopology {
    LinkwitzRiley4,
    Butterworth2,
    LinkwitzRiley8,
}

impl CrossoverTopology {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::LinkwitzRiley4 => "Linkwitz-Riley 四阶（24dB/oct）",
            Self::Butterworth2 => "Butterworth 二阶（12dB/oct）",
            Self::LinkwitzRiley8 => "Linkwitz-Riley 八阶（48dB/oct）",
        }
    }

    pub fn slope_db_per_oct(self) -> f64 {
        match self {
            Self::LinkwitzRiley4 => LR4_SLOPE_DB_PER_OCT,
            Self::Butterworth2 => 12.0,
            Self::LinkwitzRiley8 => 48.0,
        }
    }

    pub fn is_canonical_spec(self) -> bool {
        matches!(self, Self::LinkwitzRiley4)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfeCalibrationMode {
    Off,
    InBandPlus10dB,
    AttenuatedBypassMinus10dB,
}

impl LfeCalibrationMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭（0dB 直通）",
            Self::InBandPlus10dB => "带内 +10dB 监听校准偏置",
            Self::AttenuatedBypassMinus10dB => "衰减旁路 -10dB（参考兼容）",
        }
    }

    pub fn expected_gain_db(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::InBandPlus10dB => LFE_CALIBRATION_GAIN_DB,
            Self::AttenuatedBypassMinus10dB => -LFE_CALIBRATION_GAIN_DB,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfeFilterProfile {
    Brickwall120Hz,
    Steep120Hz,
    ExtendedOverLimit,
}

impl LfeFilterProfile {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Brickwall120Hz => "120Hz 砖墙低通（规范推荐）",
            Self::Steep120Hz => "120Hz 陡峭低通",
            Self::ExtendedOverLimit => "超限扩展低通（不合规）",
        }
    }

    pub fn recommended_order(self) -> u8 {
        match self {
            Self::Brickwall120Hz => 8,
            Self::Steep120Hz => 4,
            Self::ExtendedOverLimit => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SummingMode {
    PowerUncorrelated,
    VoltageCoherent,
    WeightedHybrid,
}

impl SummingMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::PowerUncorrelated => "非相干功率求和",
            Self::VoltageCoherent => "相干电压求和（最坏过载估算）",
            Self::WeightedHybrid => "加权混合求和",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolarityState {
    Normal,
    Inverted,
}

impl PolarityState {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Normal => "正相（0°）",
            Self::Inverted => "反相（180°）",
        }
    }

    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }

    pub fn phase_offset_deg(self) -> f64 {
        match self {
            Self::Normal => 0.0,
            Self::Inverted => 180.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseRiskLevel {
    Aligned,
    MildDrift,
    SevereCancellation,
    PolarityInverted,
}

impl PhaseRiskLevel {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Aligned => "相位对齐良好",
            Self::MildDrift => "轻微相位漂移",
            Self::SevereCancellation => "严重相位抵消风险",
            Self::PolarityInverted => "极性反相抵消",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HeadroomSeverity {
    Nominal,
    Caution,
    OverloadRisk,
    CriticalClip,
}

impl HeadroomSeverity {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Nominal => "净空充足",
            Self::Caution => "接近安全余量阈值",
            Self::OverloadRisk => "存在求和过载风险",
            Self::CriticalClip => "严重削波过载",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutingTarget {
    DirectMainOnly,
    CrossoverSplit,
    LfeDedicatedSub,
    SubAndMainDoubleBass,
}

impl RoutingTarget {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::DirectMainOnly => "主声道全频直通",
            Self::CrossoverSplit => "LR4 分频（主高通 + 超低音低通）",
            Self::LfeDedicatedSub => "LFE 独立低通直入超低音",
            Self::SubAndMainDoubleBass => "双低音模式（主全频 + 超低音叠加）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComplianceStatus {
    Compliant,
    Warning,
    Rejected,
}

impl ComplianceStatus {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Compliant => "合规通过",
            Self::Warning => "带告警通过",
            Self::Rejected => "不合规拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComplianceRuleCode {
    CrossoverRange,
    NonCanonicalTopology,
    LfeBrickwallCutoff,
    LfeFilterOrder,
    LfeCalibrationOffset,
    LfeStopbandAttenuation,
    HeadroomOverload,
    HeadroomMarginTight,
    PhaseAlignment,
    GroupDelayMismatch,
    DoubleBassActive,
    MissingLimiterProtection,
    HeightSpeakerLarge,
    LfePolarityInverted,
}

impl ComplianceRuleCode {
    pub fn code(self) -> &'static str {
        match self {
            Self::CrossoverRange => "BM-XO-001",
            Self::NonCanonicalTopology => "BM-XO-002",
            Self::LfeBrickwallCutoff => "BM-LFE-001",
            Self::LfeFilterOrder => "BM-LFE-002",
            Self::LfeCalibrationOffset => "BM-LFE-003",
            Self::LfeStopbandAttenuation => "BM-LFE-004",
            Self::HeadroomOverload => "BM-HR-001",
            Self::HeadroomMarginTight => "BM-HR-002",
            Self::PhaseAlignment => "BM-PH-001",
            Self::GroupDelayMismatch => "BM-PH-002",
            Self::DoubleBassActive => "BM-RT-001",
            Self::MissingLimiterProtection => "BM-HR-003",
            Self::HeightSpeakerLarge => "BM-RT-002",
            Self::LfePolarityInverted => "BM-PH-003",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelBassConfig {
    pub role: ChannelRole,
    pub size: SpeakerSize,
    pub crossover_hz: f64,
    pub trim_db: f64,
    pub polarity: PolarityState,
    pub delay_ms: f64,
    pub double_bass_enabled: bool,
}

impl ChannelBassConfig {
    pub fn new_default(role: ChannelRole, global_crossover_hz: f64) -> Self {
        Self {
            role,
            size: role.default_speaker_size(),
            crossover_hz: global_crossover_hz,
            trim_db: 0.0,
            polarity: PolarityState::Normal,
            delay_ms: 0.0,
            double_bass_enabled: false,
        }
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        ensure_finite(self.crossover_hz, "crossover_hz")?;
        ensure_finite(self.trim_db, "trim_db")?;
        ensure_finite(self.delay_ms, "delay_ms")?;

        if self.role.is_lfe() && self.size == SpeakerSize::Small {
            return Err(BassManagementError::LfeCannotBeSmall);
        }
        if self.size == SpeakerSize::Small
            && !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.crossover_hz)
        {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                channel: Some(self.role),
                freq_hz: self.crossover_hz,
            });
        }
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.trim_db) {
            return Err(BassManagementError::InvalidTrimDb {
                channel: Some(self.role),
                trim_db: self.trim_db,
            });
        }
        if !(0.0..=MAX_TIME_ALIGNMENT_DELAY_MS).contains(&self.delay_ms) {
            return Err(BassManagementError::InvalidDelayMs {
                channel: Some(self.role),
                delay_ms: self.delay_ms,
            });
        }
        Ok(())
    }

    pub fn routing_target(&self) -> RoutingTarget {
        if self.role.is_lfe() {
            RoutingTarget::LfeDedicatedSub
        } else if self.size == SpeakerSize::Large && self.double_bass_enabled {
            RoutingTarget::SubAndMainDoubleBass
        } else if self.size == SpeakerSize::Large {
            RoutingTarget::DirectMainOnly
        } else {
            RoutingTarget::CrossoverSplit
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeBusConfig {
    pub enabled: bool,
    pub lpf_cutoff_hz: f64,
    pub filter_order: u8,
    pub filter_profile: LfeFilterProfile,
    pub calibration_mode: LfeCalibrationMode,
    pub calibration_gain_db: f64,
    pub trim_db: f64,
    pub polarity: PolarityState,
    pub delay_ms: f64,
}

impl Default for LfeBusConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            lpf_cutoff_hz: LFE_BRICKWALL_LPF_HZ,
            filter_order: 8,
            filter_profile: LfeFilterProfile::Brickwall120Hz,
            calibration_mode: LfeCalibrationMode::InBandPlus10dB,
            calibration_gain_db: LFE_CALIBRATION_GAIN_DB,
            trim_db: 0.0,
            polarity: PolarityState::Normal,
            delay_ms: 0.0,
        }
    }
}

impl LfeBusConfig {
    pub fn validate(&self) -> Result<(), BassManagementError> {
        ensure_finite(self.lpf_cutoff_hz, "lfe.lpf_cutoff_hz")?;
        ensure_finite(self.calibration_gain_db, "lfe.calibration_gain_db")?;
        ensure_finite(self.trim_db, "lfe.trim_db")?;
        ensure_finite(self.delay_ms, "lfe.delay_ms")?;

        if self.lpf_cutoff_hz <= 0.0 || self.lpf_cutoff_hz > LFE_BRICKWALL_LPF_HZ {
            return Err(BassManagementError::InvalidLfeCutoffFrequency(
                self.lpf_cutoff_hz,
            ));
        }
        if self.filter_order < MIN_LFE_FILTER_ORDER
            || self.filter_order > MAX_LFE_FILTER_ORDER
            || !self.filter_order.is_multiple_of(2)
        {
            return Err(BassManagementError::InvalidLfeFilterOrder(
                self.filter_order,
            ));
        }
        let expected = self.calibration_mode.expected_gain_db();
        if (self.calibration_gain_db - expected).abs() > 0.01 {
            return Err(BassManagementError::InvalidCalibrationGain {
                mode: self.calibration_mode,
                gain_db: self.calibration_gain_db,
            });
        }
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.trim_db) {
            return Err(BassManagementError::InvalidTrimDb {
                channel: Some(ChannelRole::Lfe),
                trim_db: self.trim_db,
            });
        }
        if !(0.0..=MAX_TIME_ALIGNMENT_DELAY_MS).contains(&self.delay_ms) {
            return Err(BassManagementError::InvalidDelayMs {
                channel: Some(ChannelRole::Lfe),
                delay_ms: self.delay_ms,
            });
        }
        Ok(())
    }

    pub fn effective_in_band_gain_db(&self) -> f64 {
        if !self.enabled {
            FLOOR_DB
        } else {
            self.calibration_gain_db + self.trim_db
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubwooferOutputConfig {
    pub ceiling_dbfs: f64,
    pub safety_margin_db: f64,
    pub limiter_enabled: bool,
    pub limiter_threshold_dbfs: f64,
    pub phase_deg: f64,
    pub delay_ms: f64,
}

impl Default for SubwooferOutputConfig {
    fn default() -> Self {
        Self {
            ceiling_dbfs: DEFAULT_SUB_CEILING_DBFS,
            safety_margin_db: DEFAULT_SAFETY_MARGIN_DB,
            limiter_enabled: true,
            limiter_threshold_dbfs: DEFAULT_SUB_CEILING_DBFS - DEFAULT_SAFETY_MARGIN_DB,
            phase_deg: 0.0,
            delay_ms: 0.0,
        }
    }
}

impl SubwooferOutputConfig {
    pub fn validate(&self) -> Result<(), BassManagementError> {
        ensure_finite(self.ceiling_dbfs, "subwoofer.ceiling_dbfs")?;
        ensure_finite(self.safety_margin_db, "subwoofer.safety_margin_db")?;
        ensure_finite(
            self.limiter_threshold_dbfs,
            "subwoofer.limiter_threshold_dbfs",
        )?;
        ensure_finite(self.phase_deg, "subwoofer.phase_deg")?;
        ensure_finite(self.delay_ms, "subwoofer.delay_ms")?;

        if !(MIN_SUB_HEADROOM_CEILING_DBFS..=MAX_SUB_HEADROOM_CEILING_DBFS)
            .contains(&self.ceiling_dbfs)
        {
            return Err(BassManagementError::InvalidCeilingDbfs(self.ceiling_dbfs));
        }
        if !(MIN_SAFETY_MARGIN_DB..=MAX_SAFETY_MARGIN_DB).contains(&self.safety_margin_db) {
            return Err(BassManagementError::InvalidSafetyMarginDb(
                self.safety_margin_db,
            ));
        }
        if !(0.0..=MAX_TIME_ALIGNMENT_DELAY_MS).contains(&self.delay_ms) {
            return Err(BassManagementError::InvalidDelayMs {
                channel: None,
                delay_ms: self.delay_ms,
            });
        }
        Ok(())
    }

    pub fn effective_safe_ceiling_dbfs(&self) -> f64 {
        self.ceiling_dbfs - self.safety_margin_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementProfile {
    pub name: String,
    pub layout: SpeakerLayout,
    pub sample_rate_hz: u32,
    pub topology: CrossoverTopology,
    pub global_crossover_hz: f64,
    pub channels: BTreeMap<ChannelRole, ChannelBassConfig>,
    pub lfe: LfeBusConfig,
    pub subwoofer: SubwooferOutputConfig,
    pub summing_mode: SummingMode,
    pub reference_signal_dbfs: f64,
}

impl BassManagementProfile {
    pub fn new_standard(
        name: impl Into<String>,
        layout: SpeakerLayout,
        sample_rate_hz: u32,
    ) -> Result<Self, BassManagementError> {
        let profile_name = name.into();
        if profile_name.trim().is_empty() {
            return Err(BassManagementError::InvalidProfileName);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(BassManagementError::InvalidSampleRate(sample_rate_hz));
        }

        let mut channels = BTreeMap::new();
        for &role in layout.channel_order() {
            channels.insert(
                role,
                ChannelBassConfig::new_default(role, DEFAULT_CROSSOVER_HZ),
            );
        }

        Ok(Self {
            name: profile_name,
            layout,
            sample_rate_hz,
            topology: CrossoverTopology::LinkwitzRiley4,
            global_crossover_hz: DEFAULT_CROSSOVER_HZ,
            channels,
            lfe: LfeBusConfig::default(),
            subwoofer: SubwooferOutputConfig::default(),
            summing_mode: SummingMode::WeightedHybrid,
            reference_signal_dbfs: DEFAULT_REFERENCE_SIGNAL_DBFS,
        })
    }

    pub fn set_channel_size(
        &mut self,
        role: ChannelRole,
        size: SpeakerSize,
    ) -> Result<(), BassManagementError> {
        if !self.layout.contains_channel(role) {
            return Err(BassManagementError::UnexpectedChannelForLayout {
                layout: self.layout,
                channel: role,
            });
        }
        if role.is_lfe() && size == SpeakerSize::Small {
            return Err(BassManagementError::LfeCannotBeSmall);
        }
        let entry = self
            .channels
            .get_mut(&role)
            .ok_or(BassManagementError::MissingChannelConfig(role))?;
        entry.size = size;
        if size == SpeakerSize::Large {
            entry.double_bass_enabled = false;
        }
        Ok(())
    }

    pub fn set_all_non_lfe_crossover_hz(
        &mut self,
        freq_hz: f64,
    ) -> Result<(), BassManagementError> {
        ensure_finite(freq_hz, "global_crossover_hz")?;
        if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&freq_hz) {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                channel: None,
                freq_hz,
            });
        }
        self.global_crossover_hz = freq_hz;
        for (role, cfg) in &mut self.channels {
            if !role.is_lfe() {
                cfg.crossover_hz = freq_hz;
            }
        }
        Ok(())
    }

    pub fn set_channel_crossover_hz(
        &mut self,
        role: ChannelRole,
        freq_hz: f64,
    ) -> Result<(), BassManagementError> {
        ensure_finite(freq_hz, "channel.crossover_hz")?;
        if !self.layout.contains_channel(role) {
            return Err(BassManagementError::UnexpectedChannelForLayout {
                layout: self.layout,
                channel: role,
            });
        }
        if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&freq_hz) {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                channel: Some(role),
                freq_hz,
            });
        }
        let entry = self
            .channels
            .get_mut(&role)
            .ok_or(BassManagementError::MissingChannelConfig(role))?;
        entry.crossover_hz = freq_hz;
        Ok(())
    }

    pub fn small_channel_roles(&self) -> BTreeSet<ChannelRole> {
        self.channels
            .iter()
            .filter(|(role, cfg)| !role.is_lfe() && cfg.size == SpeakerSize::Small)
            .map(|(role, _)| *role)
            .collect()
    }

    pub fn large_channel_roles(&self) -> BTreeSet<ChannelRole> {
        self.channels
            .iter()
            .filter(|(role, cfg)| !role.is_lfe() && cfg.size == SpeakerSize::Large)
            .map(|(role, _)| *role)
            .collect()
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        if self.name.trim().is_empty() {
            return Err(BassManagementError::InvalidProfileName);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(BassManagementError::InvalidSampleRate(self.sample_rate_hz));
        }
        ensure_finite(self.global_crossover_hz, "global_crossover_hz")?;
        if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&self.global_crossover_hz) {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                channel: None,
                freq_hz: self.global_crossover_hz,
            });
        }
        ensure_finite(self.reference_signal_dbfs, "reference_signal_dbfs")?;
        if !(MIN_REFERENCE_SIGNAL_DBFS..=MAX_REFERENCE_SIGNAL_DBFS)
            .contains(&self.reference_signal_dbfs)
        {
            return Err(BassManagementError::InvalidReferenceSignalDbfs(
                self.reference_signal_dbfs,
            ));
        }
        for &role in self.channels.keys() {
            if !self.layout.contains_channel(role) {
                return Err(BassManagementError::UnexpectedChannelForLayout {
                    layout: self.layout,
                    channel: role,
                });
            }
        }
        for &role in self.layout.channel_order() {
            let cfg = self
                .channels
                .get(&role)
                .ok_or(BassManagementError::MissingChannelConfig(role))?;
            cfg.validate()?;
        }
        self.lfe.validate()?;
        self.subwoofer.validate()?;
        Ok(())
    }

    pub fn build_routing_table(&self) -> BTreeMap<ChannelRole, ChannelRoutingDecision> {
        let mut table = BTreeMap::new();
        for &role in self.layout.channel_order() {
            if let Some(cfg) = self.channels.get(&role) {
                let target = cfg.routing_target();
                let (main_gain_db, sub_gain_db, eff_xo) = match target {
                    RoutingTarget::DirectMainOnly => (cfg.trim_db, FLOOR_DB, None),
                    RoutingTarget::CrossoverSplit => {
                        (cfg.trim_db, cfg.trim_db, Some(cfg.crossover_hz))
                    }
                    RoutingTarget::LfeDedicatedSub => (
                        FLOOR_DB,
                        self.lfe.effective_in_band_gain_db(),
                        Some(self.lfe.lpf_cutoff_hz),
                    ),
                    RoutingTarget::SubAndMainDoubleBass => {
                        (cfg.trim_db, cfg.trim_db, Some(cfg.crossover_hz))
                    }
                };
                let effective_delay_ms = if role.is_lfe() {
                    self.lfe.delay_ms + self.subwoofer.delay_ms
                } else {
                    cfg.delay_ms
                };
                table.insert(
                    role,
                    ChannelRoutingDecision {
                        role,
                        target,
                        main_gain_db,
                        sub_gain_db,
                        effective_crossover_hz: eff_xo,
                        polarity: if role.is_lfe() {
                            self.lfe.polarity
                        } else {
                            cfg.polarity
                        },
                        effective_delay_ms,
                    },
                );
            }
        }
        table
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelRoutingDecision {
    pub role: ChannelRole,
    pub target: RoutingTarget,
    pub main_gain_db: f64,
    pub sub_gain_db: f64,
    pub effective_crossover_hz: Option<f64>,
    pub polarity: PolarityState,
    pub effective_delay_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Complex64 {
    pub re: f64,
    pub im: f64,
}

impl Complex64 {
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    pub fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    pub fn div(self, rhs: Self) -> Option<Self> {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom <= LINEAR_EPSILON * LINEAR_EPSILON {
            None
        } else {
            Some(Self {
                re: (self.re * rhs.re + self.im * rhs.im) / denom,
                im: (self.im * rhs.re - self.re * rhs.im) / denom,
            })
        }
    }

    pub fn magnitude(self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }

    pub fn phase_deg(self) -> f64 {
        self.im.atan2(self.re).to_degrees()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoefficients {
    pub fn butterworth_lowpass(
        cutoff_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, BassManagementError> {
        Self::lowpass_with_q(cutoff_hz, sample_rate_hz, 1.0 / SQRT_2)
    }

    pub fn butterworth_highpass(
        cutoff_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<Self, BassManagementError> {
        Self::highpass_with_q(cutoff_hz, sample_rate_hz, 1.0 / SQRT_2)
    }

    pub fn lowpass_with_q(
        cutoff_hz: f64,
        sample_rate_hz: u32,
        q: f64,
    ) -> Result<Self, BassManagementError> {
        validate_filter_freq(cutoff_hz, sample_rate_hz)?;
        ensure_finite(q, "q")?;
        if q <= 0.0 {
            return Err(BassManagementError::InvalidFilterDenominator);
        }
        let omega = 2.0 * PI * cutoff_hz / f64::from(sample_rate_hz);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        if a0.abs() <= LINEAR_EPSILON {
            return Err(BassManagementError::InvalidFilterDenominator);
        }
        Ok(Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        })
    }

    pub fn highpass_with_q(
        cutoff_hz: f64,
        sample_rate_hz: u32,
        q: f64,
    ) -> Result<Self, BassManagementError> {
        validate_filter_freq(cutoff_hz, sample_rate_hz)?;
        ensure_finite(q, "q")?;
        if q <= 0.0 {
            return Err(BassManagementError::InvalidFilterDenominator);
        }
        let omega = 2.0 * PI * cutoff_hz / f64::from(sample_rate_hz);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        if a0.abs() <= LINEAR_EPSILON {
            return Err(BassManagementError::InvalidFilterDenominator);
        }
        Ok(Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: (-(1.0 + cos_w)) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        })
    }

    pub fn response(
        &self,
        freq_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<Complex64, BassManagementError> {
        validate_filter_freq(freq_hz, sample_rate_hz)?;
        let omega = 2.0 * PI * freq_hz / f64::from(sample_rate_hz);
        let z1 = Complex64::new(omega.cos(), -omega.sin());
        let z2 = z1.mul(z1);
        let num = Complex64::new(self.b0, 0.0)
            .add(Complex64::new(self.b1, 0.0).mul(z1))
            .add(Complex64::new(self.b2, 0.0).mul(z2));
        let den = Complex64::new(1.0, 0.0)
            .add(Complex64::new(self.a1, 0.0).mul(z1))
            .add(Complex64::new(self.a2, 0.0).mul(z2));
        num.div(den)
            .ok_or(BassManagementError::InvalidFilterDenominator)
    }

    pub fn magnitude_db(
        &self,
        freq_hz: f64,
        sample_rate_hz: u32,
    ) -> Result<f64, BassManagementError> {
        let resp = self.response(freq_hz, sample_rate_hz)?;
        Ok(linear_to_db(resp.magnitude()))
    }

    pub fn phase_deg(&self, freq_hz: f64, sample_rate_hz: u32) -> Result<f64, BassManagementError> {
        let resp = self.response(freq_hz, sample_rate_hz)?;
        Ok(resp.phase_deg())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkwitzRiley4FilterPair {
    pub crossover_hz: f64,
    pub sample_rate_hz: u32,
    pub lowpass_stage1: BiquadCoefficients,
    pub lowpass_stage2: BiquadCoefficients,
    pub highpass_stage1: BiquadCoefficients,
    pub highpass_stage2: BiquadCoefficients,
}

impl LinkwitzRiley4FilterPair {
    pub fn design(crossover_hz: f64, sample_rate_hz: u32) -> Result<Self, BassManagementError> {
        ensure_finite(crossover_hz, "crossover_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(BassManagementError::InvalidSampleRate(sample_rate_hz));
        }
        if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&crossover_hz) {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                channel: None,
                freq_hz: crossover_hz,
            });
        }
        let lp = BiquadCoefficients::butterworth_lowpass(crossover_hz, sample_rate_hz)?;
        let hp = BiquadCoefficients::butterworth_highpass(crossover_hz, sample_rate_hz)?;
        Ok(Self {
            crossover_hz,
            sample_rate_hz,
            lowpass_stage1: lp,
            lowpass_stage2: lp,
            highpass_stage1: hp,
            highpass_stage2: hp,
        })
    }

    pub fn lowpass_response(&self, freq_hz: f64) -> Result<Complex64, BassManagementError> {
        let r1 = self.lowpass_stage1.response(freq_hz, self.sample_rate_hz)?;
        let r2 = self.lowpass_stage2.response(freq_hz, self.sample_rate_hz)?;
        Ok(r1.mul(r2))
    }

    pub fn highpass_response(&self, freq_hz: f64) -> Result<Complex64, BassManagementError> {
        let r1 = self
            .highpass_stage1
            .response(freq_hz, self.sample_rate_hz)?;
        let r2 = self
            .highpass_stage2
            .response(freq_hz, self.sample_rate_hz)?;
        Ok(r1.mul(r2))
    }

    pub fn summed_response(&self, freq_hz: f64) -> Result<Complex64, BassManagementError> {
        let lp = self.lowpass_response(freq_hz)?;
        let hp = self.highpass_response(freq_hz)?;
        Ok(lp.add(hp))
    }

    pub fn lowpass_magnitude_db(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        Ok(linear_to_db(self.lowpass_response(freq_hz)?.magnitude()))
    }

    pub fn highpass_magnitude_db(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        Ok(linear_to_db(self.highpass_response(freq_hz)?.magnitude()))
    }

    pub fn summed_magnitude_db(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        Ok(linear_to_db(self.summed_response(freq_hz)?.magnitude()))
    }

    pub fn phase_difference_deg(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        let lp = self.lowpass_response(freq_hz)?.phase_deg();
        let hp = self.highpass_response(freq_hz)?.phase_deg();
        Ok(wrap_phase_delta_deg(hp - lp))
    }

    pub fn estimate_group_delay_ms(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        let df = (freq_hz * 0.005).max(0.25);
        let f_lo = (freq_hz - df).max(1.0);
        let f_hi = (freq_hz + df).min(f64::from(self.sample_rate_hz) * 0.49);
        let p_lo = self.summed_response(f_lo)?.phase_deg();
        let p_hi = self.summed_response(f_hi)?.phase_deg();
        let dp_deg = wrap_phase_delta_deg(p_hi - p_lo);
        let dp_rad = dp_deg.to_radians();
        let dw = 2.0 * PI * (f_hi - f_lo);
        if dw <= LINEAR_EPSILON {
            return Err(BassManagementError::InvalidTestFrequency(freq_hz));
        }
        Ok((-dp_rad / dw) * 1000.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeBrickwallFilterChain {
    pub cutoff_hz: f64,
    pub order: u8,
    pub sample_rate_hz: u32,
    pub stages: Vec<BiquadCoefficients>,
}

impl LfeBrickwallFilterChain {
    pub fn design(
        cutoff_hz: f64,
        order: u8,
        sample_rate_hz: u32,
    ) -> Result<Self, BassManagementError> {
        ensure_finite(cutoff_hz, "lfe.lpf_cutoff_hz")?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(BassManagementError::InvalidSampleRate(sample_rate_hz));
        }
        if cutoff_hz <= 0.0 || cutoff_hz > LFE_BRICKWALL_LPF_HZ {
            return Err(BassManagementError::InvalidLfeCutoffFrequency(cutoff_hz));
        }
        if order < MIN_LFE_FILTER_ORDER || order > MAX_LFE_FILTER_ORDER || !order.is_multiple_of(2)
        {
            return Err(BassManagementError::InvalidLfeFilterOrder(order));
        }

        let stage_count = usize::from(order / 2);
        let mut stages = Vec::with_capacity(stage_count);
        for k in 0..stage_count {
            let angle = PI * (2.0 * (k as f64) + 1.0) / (2.0 * f64::from(order));
            let q = 1.0 / (2.0 * angle.cos());
            stages.push(BiquadCoefficients::lowpass_with_q(
                cutoff_hz,
                sample_rate_hz,
                q,
            )?);
        }

        Ok(Self {
            cutoff_hz,
            order,
            sample_rate_hz,
            stages,
        })
    }

    pub fn response(&self, freq_hz: f64) -> Result<Complex64, BassManagementError> {
        let mut total = Complex64::new(1.0, 0.0);
        for stage in &self.stages {
            total = total.mul(stage.response(freq_hz, self.sample_rate_hz)?);
        }
        Ok(total)
    }

    pub fn magnitude_db(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        Ok(linear_to_db(self.response(freq_hz)?.magnitude()))
    }

    pub fn stopband_attenuation_db(&self, freq_hz: f64) -> Result<f64, BassManagementError> {
        Ok(-self.magnitude_db(freq_hz)?)
    }

    pub fn meets_brickwall_stopband(&self) -> Result<bool, BassManagementError> {
        let double_hz = self.cutoff_hz * 2.0;
        let atten_db = self.stopband_attenuation_db(double_hz)?;
        Ok(atten_db >= MIN_ATTENUATION_AT_DOUBLE_LPF_DB)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCoherenceReport {
    pub freq_hz: f64,
    pub main_phase_deg: f64,
    pub sub_phase_deg: f64,
    pub phase_delta_deg: f64,
    pub effective_delta_deg: f64,
    pub coherent_sum_gain_db: f64,
    pub risk_level: PhaseRiskLevel,
    pub message_zh: String,
}

pub fn evaluate_phase_coherence(
    profile: &BassManagementProfile,
    freq_hz: f64,
) -> Result<PhaseCoherenceReport, BassManagementError> {
    ensure_finite(freq_hz, "freq_hz")?;
    if !(MIN_PHASE_TEST_HZ..=MAX_PHASE_TEST_HZ).contains(&freq_hz) {
        return Err(BassManagementError::InvalidTestFrequency(freq_hz));
    }

    let front_delay_ms = profile
        .channels
        .get(&ChannelRole::FrontLeft)
        .map(|c| c.delay_ms)
        .unwrap_or(0.0);
    let front_polarity = profile
        .channels
        .get(&ChannelRole::FrontLeft)
        .map(|c| c.polarity)
        .unwrap_or(PolarityState::Normal);

    let sub_delay_ms = profile.lfe.delay_ms + profile.subwoofer.delay_ms;
    let delay_phase_deg = 360.0 * freq_hz * ((sub_delay_ms - front_delay_ms) / 1000.0);

    let main_phase_deg = normalize_phase_deg(front_polarity.phase_offset_deg());
    let sub_phase_deg = normalize_phase_deg(
        profile.lfe.polarity.phase_offset_deg() + profile.subwoofer.phase_deg + delay_phase_deg,
    );

    let phase_delta_deg = wrap_phase_delta_deg(sub_phase_deg - main_phase_deg);
    let effective_delta_deg = phase_delta_deg.abs();

    let delta_rad = effective_delta_deg.to_radians();
    let sum_linear = (2.0 + 2.0 * delta_rad.cos()).max(0.0).sqrt();
    let coherent_sum_gain_db = linear_to_db(sum_linear * 0.5);

    let (risk_level, message_zh) = if effective_delta_deg >= POLARITY_INVERTED_THRESHOLD_DEG {
        (
            PhaseRiskLevel::PolarityInverted,
            format!(
                "在 {freq_hz:.1}Hz 处主副声道相位差达 {effective_delta_deg:.1}°，存在极性反相抵消"
            ),
        )
    } else if effective_delta_deg >= CANCELLATION_WARNING_DEG {
        (
            PhaseRiskLevel::SevereCancellation,
            format!(
                "在 {freq_hz:.1}Hz 处主副声道相位差为 {effective_delta_deg:.1}°，可能引起严重低频陷波"
            ),
        )
    } else if effective_delta_deg > COHERENT_PHASE_TOLERANCE_DEG {
        (
            PhaseRiskLevel::MildDrift,
            format!(
                "在 {freq_hz:.1}Hz 处存在 {effective_delta_deg:.1}° 相位漂移，建议微调超低音延迟或相位"
            ),
        )
    } else {
        (
            PhaseRiskLevel::Aligned,
            format!("在 {freq_hz:.1}Hz 处主副声道相位差仅 {effective_delta_deg:.1}°，对齐良好"),
        )
    };

    Ok(PhaseCoherenceReport {
        freq_hz,
        main_phase_deg,
        sub_phase_deg,
        phase_delta_deg,
        effective_delta_deg,
        coherent_sum_gain_db,
        risk_level,
        message_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadroomBudgetReport {
    pub layout: SpeakerLayout,
    pub small_channel_count: usize,
    pub lfe_contribution_db: f64,
    pub main_sum_coherent_dbfs: f64,
    pub main_sum_uncorrelated_dbfs: f64,
    pub lfe_peak_dbfs: f64,
    pub combined_coherent_dbfs: f64,
    pub combined_uncorrelated_dbfs: f64,
    pub combined_hybrid_dbfs: f64,
    pub active_estimate_dbfs: f64,
    pub ceiling_dbfs: f64,
    pub margin_to_ceiling_db: f64,
    pub recommended_trim_db: f64,
    pub severity: HeadroomSeverity,
    pub message_zh: String,
}

pub fn calculate_headroom_budget(
    profile: &BassManagementProfile,
) -> Result<HeadroomBudgetReport, BassManagementError> {
    profile.validate()?;
    calculate_headroom_budget_with_weight(profile, DEFAULT_HYBRID_COHERENCE_WEIGHT)
}

pub fn calculate_headroom_budget_with_weight(
    profile: &BassManagementProfile,
    coherence_weight: f64,
) -> Result<HeadroomBudgetReport, BassManagementError> {
    ensure_finite(coherence_weight, "coherence_weight")?;
    if !(0.0..=1.0).contains(&coherence_weight) {
        return Err(BassManagementError::InvalidCoherenceWeight(
            coherence_weight,
        ));
    }

    let ref_db = profile.reference_signal_dbfs;
    let mut main_linear_voltage = 0.0;
    let mut main_linear_power = 0.0;
    let mut small_count = 0usize;

    for (&role, cfg) in &profile.channels {
        if role.is_lfe() {
            continue;
        }
        let contributes = cfg.size == SpeakerSize::Small
            || (cfg.size == SpeakerSize::Large && cfg.double_bass_enabled);
        if contributes {
            small_count += 1;
            let extra = if cfg.size == SpeakerSize::Large && cfg.double_bass_enabled {
                DOUBLE_BASS_EXTRA_SUM_DB
            } else {
                0.0
            };
            let level_db = ref_db + cfg.trim_db + extra;
            let amp = db_to_linear(level_db);
            main_linear_voltage += amp;
            main_linear_power += amp * amp;
        }
    }

    let main_sum_coherent_dbfs = linear_to_db(main_linear_voltage);
    let main_sum_uncorrelated_dbfs = power_to_db(main_linear_power);

    let lfe_contribution_db = profile.lfe.effective_in_band_gain_db();
    let lfe_peak_dbfs = if profile.lfe.enabled {
        ref_db + lfe_contribution_db
    } else {
        FLOOR_DB
    };
    let lfe_amp = if profile.lfe.enabled {
        db_to_linear(lfe_peak_dbfs)
    } else {
        0.0
    };

    let combined_coherent_dbfs = linear_to_db(main_linear_voltage + lfe_amp);
    let combined_uncorrelated_dbfs = power_to_db(main_linear_power + lfe_amp * lfe_amp);
    let combined_hybrid_dbfs = combined_uncorrelated_dbfs
        + (combined_coherent_dbfs - combined_uncorrelated_dbfs) * coherence_weight;

    let active_estimate_dbfs = match profile.summing_mode {
        SummingMode::PowerUncorrelated => combined_uncorrelated_dbfs,
        SummingMode::VoltageCoherent => combined_coherent_dbfs,
        SummingMode::WeightedHybrid => combined_hybrid_dbfs,
    };

    let ceiling_dbfs = profile.subwoofer.ceiling_dbfs;
    let margin_to_ceiling_db = ceiling_dbfs - active_estimate_dbfs;
    let safe_ceiling = profile.subwoofer.effective_safe_ceiling_dbfs();
    let recommended_trim_db = if active_estimate_dbfs > safe_ceiling {
        safe_ceiling - active_estimate_dbfs
    } else {
        0.0
    };

    let (severity, message_zh) = if active_estimate_dbfs > ceiling_dbfs {
        (
            HeadroomSeverity::CriticalClip,
            format!(
                "超低音求和估算峰值 {active_estimate_dbfs:.2}dBFS 超过上限 {ceiling_dbfs:.2}dBFS，建议衰减 {recommended_trim_db:.2}dB"
            ),
        )
    } else if active_estimate_dbfs > safe_ceiling {
        (
            HeadroomSeverity::OverloadRisk,
            format!(
                "超低音求和估算峰值 {active_estimate_dbfs:.2}dBFS 侵入安全余量线 {safe_ceiling:.2}dBFS，建议衰减 {recommended_trim_db:.2}dB"
            ),
        )
    } else if margin_to_ceiling_db < profile.layout.nominal_headroom_reserve_db() {
        (
            HeadroomSeverity::Caution,
            format!(
                "当前净空余量 {margin_to_ceiling_db:.2}dB 低于 {} 推荐储备 {:.1}dB",
                profile.layout.display_name_zh(),
                profile.layout.nominal_headroom_reserve_db()
            ),
        )
    } else {
        (
            HeadroomSeverity::Nominal,
            format!("当前超低音净空余量为 {margin_to_ceiling_db:.2}dB，满足过载保护要求"),
        )
    };

    Ok(HeadroomBudgetReport {
        layout: profile.layout,
        small_channel_count: small_count,
        lfe_contribution_db,
        main_sum_coherent_dbfs,
        main_sum_uncorrelated_dbfs,
        lfe_peak_dbfs,
        combined_coherent_dbfs,
        combined_uncorrelated_dbfs,
        combined_hybrid_dbfs,
        active_estimate_dbfs,
        ceiling_dbfs,
        margin_to_ceiling_db,
        recommended_trim_db,
        severity,
        message_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayAlignmentRecommendation {
    pub target_delay_ms: f64,
    pub lfe_delay_ms: f64,
    pub per_channel_delay_ms: BTreeMap<ChannelRole, f64>,
    pub residual_mismatch_ms: f64,
}

pub fn recommend_delay_alignment(
    profile: &BassManagementProfile,
) -> Result<DelayAlignmentRecommendation, BassManagementError> {
    profile.validate()?;
    let mut max_delay = profile.lfe.delay_ms + profile.subwoofer.delay_ms;
    for cfg in profile.channels.values() {
        if !cfg.role.is_lfe() && cfg.delay_ms > max_delay {
            max_delay = cfg.delay_ms;
        }
    }
    let mut per_channel_delay_ms = BTreeMap::new();
    let mut max_residual = 0.0f64;
    for (&role, cfg) in &profile.channels {
        if role.is_lfe() {
            continue;
        }
        let target = max_delay;
        let residual = (target - cfg.delay_ms).abs();
        if residual > max_residual {
            max_residual = residual;
        }
        per_channel_delay_ms.insert(role, target);
    }
    let lfe_delay_ms = (max_delay - profile.subwoofer.delay_ms).max(0.0);
    Ok(DelayAlignmentRecommendation {
        target_delay_ms: max_delay,
        lfe_delay_ms,
        per_channel_delay_ms,
        residual_mismatch_ms: max_residual,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceFinding {
    pub rule_code: ComplianceRuleCode,
    pub severity: ComplianceStatus,
    pub channel: Option<ChannelRole>,
    pub message_zh: String,
    pub suggested_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceAuditReport {
    pub profile_name: String,
    pub layout: SpeakerLayout,
    pub status: ComplianceStatus,
    pub error_count: usize,
    pub warning_count: usize,
    pub findings: Vec<ComplianceFinding>,
    pub routing_table: BTreeMap<ChannelRole, ChannelRoutingDecision>,
    pub phase_report: PhaseCoherenceReport,
    pub headroom_report: HeadroomBudgetReport,
}

pub fn audit_bass_management_profile(
    profile: &BassManagementProfile,
) -> Result<ComplianceAuditReport, BassManagementError> {
    profile.validate()?;
    let mut findings = Vec::new();

    if !profile.topology.is_canonical_spec() {
        findings.push(ComplianceFinding {
            rule_code: ComplianceRuleCode::NonCanonicalTopology,
            severity: ComplianceStatus::Warning,
            channel: None,
            message_zh: format!(
                "当前分频拓扑为 {}，规范推荐 Linkwitz-Riley 四阶（24dB/oct）",
                profile.topology.display_name_zh()
            ),
            suggested_value: Some("LinkwitzRiley4".to_string()),
        });
    }

    if profile.lfe.enabled {
        let lfe_chain = LfeBrickwallFilterChain::design(
            profile.lfe.lpf_cutoff_hz,
            profile.lfe.filter_order,
            profile.sample_rate_hz,
        )?;
        if !lfe_chain.meets_brickwall_stopband()? {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::LfeStopbandAttenuation,
                severity: ComplianceStatus::Warning,
                channel: Some(ChannelRole::Lfe),
                message_zh: "LFE 低通阻带在两倍截止频率处衰减不足 24dB，建议提高至 8 阶砖墙低通"
                    .to_string(),
                suggested_value: Some("filter_order=8".to_string()),
            });
        }
        if profile.lfe.calibration_mode != LfeCalibrationMode::InBandPlus10dB {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::LfeCalibrationOffset,
                severity: ComplianceStatus::Warning,
                channel: Some(ChannelRole::Lfe),
                message_zh: format!(
                    "LFE 监听校准偏置当前为 {}，环绕声交付参考标准建议启用 +10dB 带内偏置",
                    profile.lfe.calibration_mode.display_name_zh()
                ),
                suggested_value: Some("+10.0dB".to_string()),
            });
        }
        if profile.lfe.polarity == PolarityState::Inverted {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::LfePolarityInverted,
                severity: ComplianceStatus::Warning,
                channel: Some(ChannelRole::Lfe),
                message_zh: "LFE 总线处于反相状态，可能与分频后的主声道低频产生抵消".to_string(),
                suggested_value: Some("Normal".to_string()),
            });
        }
    }

    for (&role, cfg) in &profile.channels {
        if role.is_lfe() {
            continue;
        }
        if cfg.size == SpeakerSize::Large && cfg.double_bass_enabled {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::DoubleBassActive,
                severity: ComplianceStatus::Warning,
                channel: Some(role),
                message_zh: format!(
                    "声道 {} 开启双低音叠加模式，易造成低频能量重复堆积与相位梳状滤波",
                    role.code()
                ),
                suggested_value: Some("double_bass_enabled=false".to_string()),
            });
        }
        if role.is_height() && cfg.size == SpeakerSize::Large {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::HeightSpeakerLarge,
                severity: ComplianceStatus::Warning,
                channel: Some(role),
                message_zh: format!(
                    "天空声道 {} 被设为大箱全频模式，通常建议设为 Small 并按 80–120Hz 分频",
                    role.code()
                ),
                suggested_value: Some("SpeakerSize::Small".to_string()),
            });
        }
        if cfg.size == SpeakerSize::Small {
            let group_delay_diff =
                (cfg.delay_ms - (profile.lfe.delay_ms + profile.subwoofer.delay_ms)).abs();
            if group_delay_diff > MAX_GROUP_DELAY_MISMATCH_MS {
                findings.push(ComplianceFinding {
                    rule_code: ComplianceRuleCode::GroupDelayMismatch,
                    severity: ComplianceStatus::Warning,
                    channel: Some(role),
                    message_zh: format!(
                        "声道 {} 与超低音路径延迟差为 {group_delay_diff:.2}ms，超出 {MAX_GROUP_DELAY_MISMATCH_MS:.1}ms 容差",
                        role.code()
                    ),
                    suggested_value: Some(format!("<= {MAX_GROUP_DELAY_MISMATCH_MS:.1}ms")),
                });
            }
        }
    }

    if !profile.subwoofer.limiter_enabled {
        findings.push(ComplianceFinding {
            rule_code: ComplianceRuleCode::MissingLimiterProtection,
            severity: ComplianceStatus::Warning,
            channel: None,
            message_zh: "未启用超低音求和过载限幅保护，多声道瞬态叠加可能触发削波".to_string(),
            suggested_value: Some("limiter_enabled=true".to_string()),
        });
    }

    let phase_report = evaluate_phase_coherence(profile, profile.global_crossover_hz)?;
    match phase_report.risk_level {
        PhaseRiskLevel::PolarityInverted | PhaseRiskLevel::SevereCancellation => {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::PhaseAlignment,
                severity: ComplianceStatus::Rejected,
                channel: None,
                message_zh: phase_report.message_zh.clone(),
                suggested_value: Some(format!("相位差 <= {COHERENT_PHASE_TOLERANCE_DEG:.0}°")),
            });
        }
        PhaseRiskLevel::MildDrift => {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::PhaseAlignment,
                severity: ComplianceStatus::Warning,
                channel: None,
                message_zh: phase_report.message_zh.clone(),
                suggested_value: Some(format!("相位差 <= {COHERENT_PHASE_TOLERANCE_DEG:.0}°")),
            });
        }
        PhaseRiskLevel::Aligned => {}
    }

    let headroom_report = calculate_headroom_budget(profile)?;
    match headroom_report.severity {
        HeadroomSeverity::CriticalClip => {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::HeadroomOverload,
                severity: ComplianceStatus::Rejected,
                channel: None,
                message_zh: headroom_report.message_zh.clone(),
                suggested_value: Some(format!("{:.2}dB", headroom_report.recommended_trim_db)),
            });
        }
        HeadroomSeverity::OverloadRisk | HeadroomSeverity::Caution => {
            findings.push(ComplianceFinding {
                rule_code: ComplianceRuleCode::HeadroomMarginTight,
                severity: ComplianceStatus::Warning,
                channel: None,
                message_zh: headroom_report.message_zh.clone(),
                suggested_value: Some(format!("{:.2}dB", headroom_report.recommended_trim_db)),
            });
        }
        HeadroomSeverity::Nominal => {}
    }

    let error_count = findings
        .iter()
        .filter(|f| f.severity == ComplianceStatus::Rejected)
        .count();
    let warning_count = findings
        .iter()
        .filter(|f| f.severity == ComplianceStatus::Warning)
        .count();

    let status = if error_count > 0 {
        ComplianceStatus::Rejected
    } else if warning_count > 0 {
        ComplianceStatus::Warning
    } else {
        ComplianceStatus::Compliant
    };

    Ok(ComplianceAuditReport {
        profile_name: profile.name.clone(),
        layout: profile.layout,
        status,
        error_count,
        warning_count,
        findings,
        routing_table: profile.build_routing_table(),
        phase_report,
        headroom_report,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BassManagementPresetKind {
    DolbyAtmos714Reference,
    Cinema51Small80Hz,
    Music71LargeFronts,
    Broadcast51Compact,
    SmallStudio714Tight,
}

impl BassManagementPresetKind {
    pub fn build(self, sample_rate_hz: u32) -> Result<BassManagementProfile, BassManagementError> {
        match self {
            Self::DolbyAtmos714Reference => {
                let mut p = BassManagementProfile::new_standard(
                    "atmos-714-reference",
                    SpeakerLayout::Atmos714,
                    sample_rate_hz,
                )?;
                p.set_all_non_lfe_crossover_hz(80.0)?;
                p.reference_signal_dbfs = -27.0;
                p.subwoofer.safety_margin_db = 1.5;
                Ok(p)
            }
            Self::Cinema51Small80Hz => {
                let mut p = BassManagementProfile::new_standard(
                    "cinema-51-small-80hz",
                    SpeakerLayout::Surround51,
                    sample_rate_hz,
                )?;
                p.set_all_non_lfe_crossover_hz(80.0)?;
                p.reference_signal_dbfs = -20.0;
                Ok(p)
            }
            Self::Music71LargeFronts => {
                let mut p = BassManagementProfile::new_standard(
                    "music-71-large-fronts",
                    SpeakerLayout::Surround71,
                    sample_rate_hz,
                )?;
                p.set_channel_size(ChannelRole::FrontLeft, SpeakerSize::Large)?;
                p.set_channel_size(ChannelRole::FrontRight, SpeakerSize::Large)?;
                p.set_all_non_lfe_crossover_hz(60.0)?;
                p.reference_signal_dbfs = -18.0;
                Ok(p)
            }
            Self::Broadcast51Compact => {
                let mut p = BassManagementProfile::new_standard(
                    "broadcast-51-compact",
                    SpeakerLayout::Surround51,
                    sample_rate_hz,
                )?;
                p.set_all_non_lfe_crossover_hz(100.0)?;
                p.lfe.lpf_cutoff_hz = 120.0;
                p.reference_signal_dbfs = -23.0;
                Ok(p)
            }
            Self::SmallStudio714Tight => {
                let mut p = BassManagementProfile::new_standard(
                    "small-studio-714-tight",
                    SpeakerLayout::Atmos714,
                    sample_rate_hz,
                )?;
                p.set_all_non_lfe_crossover_hz(90.0)?;
                p.set_channel_crossover_hz(ChannelRole::TopFrontLeft, 120.0)?;
                p.set_channel_crossover_hz(ChannelRole::TopFrontRight, 120.0)?;
                p.set_channel_crossover_hz(ChannelRole::TopRearLeft, 120.0)?;
                p.set_channel_crossover_hz(ChannelRole::TopRearRight, 120.0)?;
                p.reference_signal_dbfs = -24.0;
                Ok(p)
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct BassManagementRegistry {
    profiles: BTreeMap<String, BassManagementProfile>,
    muted_channels: BTreeSet<ChannelRole>,
}

impl BassManagementRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
            muted_channels: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, profile: BassManagementProfile) -> Result<(), BassManagementError> {
        profile.validate()?;
        if self.profiles.len() >= MAX_BATCH_PROFILES {
            return Err(BassManagementError::RegistryCapacityExceeded(
                MAX_BATCH_PROFILES,
            ));
        }
        if self.profiles.contains_key(&profile.name) {
            return Err(BassManagementError::DuplicateProfileName(profile.name));
        }
        self.profiles.insert(profile.name.clone(), profile);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&BassManagementProfile, BassManagementError> {
        self.profiles
            .get(name)
            .ok_or_else(|| BassManagementError::ProfileNotFound(name.to_string()))
    }

    pub fn remove(&mut self, name: &str) -> Result<BassManagementProfile, BassManagementError> {
        self.profiles
            .remove(name)
            .ok_or_else(|| BassManagementError::ProfileNotFound(name.to_string()))
    }

    pub fn len(&self) -> usize {
        self.profiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.profiles.is_empty()
    }

    pub fn names(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn set_channel_muted(&mut self, role: ChannelRole, muted: bool) {
        if muted {
            self.muted_channels.insert(role);
        } else {
            self.muted_channels.remove(&role);
        }
    }

    pub fn is_channel_muted(&self, role: ChannelRole) -> bool {
        self.muted_channels.contains(&role)
    }

    pub fn audit_all(
        &self,
    ) -> Result<BTreeMap<String, ComplianceAuditReport>, BassManagementError> {
        let mut results = BTreeMap::new();
        for (name, profile) in &self.profiles {
            results.insert(name.clone(), audit_bass_management_profile(profile)?);
        }
        Ok(results)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= FLOOR_DB {
        0.0
    } else {
        10.0f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= LINEAR_EPSILON {
        FLOOR_DB
    } else {
        20.0 * linear.log10()
    }
}

pub fn power_to_db(power: f64) -> f64 {
    if !power.is_finite() || power <= LINEAR_EPSILON * LINEAR_EPSILON {
        FLOOR_DB
    } else {
        10.0 * power.log10()
    }
}

pub fn normalize_phase_deg(deg: f64) -> f64 {
    let mut wrapped = deg % 360.0;
    if wrapped < 0.0 {
        wrapped += 360.0;
    }
    wrapped
}

pub fn wrap_phase_delta_deg(delta: f64) -> f64 {
    let mut wrapped = (delta + 180.0) % 360.0;
    if wrapped < 0.0 {
        wrapped += 360.0;
    }
    wrapped - 180.0
}

fn ensure_finite(value: f64, label: &str) -> Result<(), BassManagementError> {
    if !value.is_finite() {
        return Err(BassManagementError::NonFiniteNumericInput(
            label.to_string(),
        ));
    }
    Ok(())
}

fn validate_filter_freq(freq_hz: f64, sample_rate_hz: u32) -> Result<(), BassManagementError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(BassManagementError::InvalidSampleRate(sample_rate_hz));
    }
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= f64::from(sample_rate_hz) * 0.5 {
        return Err(BassManagementError::InvalidTestFrequency(freq_hz));
    }
    Ok(())
}
