use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_CROSSOVER_HZ: f64 = 40.0;
const MAX_CROSSOVER_HZ: f64 = 200.0;
const DEFAULT_CROSSOVER_HZ: f64 = 80.0;
const MIN_LFE_LOWPASS_HZ: f64 = 40.0;
const MAX_LFE_LOWPASS_HZ: f64 = 160.0;
const DEFAULT_LFE_LOWPASS_HZ: f64 = 120.0;
const STANDARD_LFE_BOOST_DB: f64 = 10.0;
const MIN_COMPENSATION_DB: f64 = -12.0;
const MAX_COMPENSATION_DB: f64 = 15.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MAX_SUB_DELAY_MS: f64 = 30.0;
const MAX_LIMITER_CEILING_DBFS: f64 = 0.0;
const MIN_LIMITER_CEILING_DBFS: f64 = -24.0;
const NYQUIST_SAFETY_RATIO: f64 = 0.45;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const EPSILON_DB: f64 = 1e-6;
const MIN_LINEAR_DB_FLOOR: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundLayout {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl SurroundLayout {
    pub fn channels(self) -> &'static [ChannelRole] {
        match self {
            Self::Stereo20 => &[ChannelRole::L, ChannelRole::R],
            Self::Surround51 => &[
                ChannelRole::L,
                ChannelRole::R,
                ChannelRole::C,
                ChannelRole::Lfe,
                ChannelRole::Ls,
                ChannelRole::Rs,
            ],
            Self::Atmos712 => &[
                ChannelRole::L,
                ChannelRole::R,
                ChannelRole::C,
                ChannelRole::Lfe,
                ChannelRole::Ls,
                ChannelRole::Rs,
                ChannelRole::Lrs,
                ChannelRole::Rrs,
                ChannelRole::Ltm,
                ChannelRole::Rtm,
            ],
            Self::Atmos714 => &[
                ChannelRole::L,
                ChannelRole::R,
                ChannelRole::C,
                ChannelRole::Lfe,
                ChannelRole::Ls,
                ChannelRole::Rs,
                ChannelRole::Lrs,
                ChannelRole::Rrs,
                ChannelRole::Ltf,
                ChannelRole::Rtf,
                ChannelRole::Ltr,
                ChannelRole::Rtr,
            ],
            Self::Atmos914 => &[
                ChannelRole::L,
                ChannelRole::R,
                ChannelRole::C,
                ChannelRole::Lfe,
                ChannelRole::Ls,
                ChannelRole::Rs,
                ChannelRole::Lw,
                ChannelRole::Rw,
                ChannelRole::Lrs,
                ChannelRole::Rrs,
                ChannelRole::Ltf,
                ChannelRole::Rtf,
                ChannelRole::Ltr,
                ChannelRole::Rtr,
            ],
            Self::Atmos916 => &[
                ChannelRole::L,
                ChannelRole::R,
                ChannelRole::C,
                ChannelRole::Lfe,
                ChannelRole::Ls,
                ChannelRole::Rs,
                ChannelRole::Lw,
                ChannelRole::Rw,
                ChannelRole::Lrs,
                ChannelRole::Rrs,
                ChannelRole::Ltf,
                ChannelRole::Rtf,
                ChannelRole::Ltm,
                ChannelRole::Rtm,
                ChannelRole::Ltr,
                ChannelRole::Rtr,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn has_lfe(self) -> bool {
        self != Self::Stereo20
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Surround51 => "5.1 环绕声",
            Self::Atmos712 => "7.1.2 全景声床",
            Self::Atmos714 => "7.1.4 全景声床",
            Self::Atmos914 => "9.1.4 全景声床",
            Self::Atmos916 => "9.1.6 全景声床",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lw,
    Rw,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

impl ChannelRole {
    pub fn is_lfe(self) -> bool {
        self == Self::Lfe
    }

    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前声道",
            Self::R => "右前声道",
            Self::C => "中置声道",
            Self::Lfe => "低频效果声道",
            Self::Ls => "左环绕声道",
            Self::Rs => "右环绕声道",
            Self::Lw => "左宽声道",
            Self::Rw => "右宽声道",
            Self::Lrs => "左后环绕声道",
            Self::Rrs => "右后环绕声道",
            Self::Ltf => "左前顶置声道",
            Self::Rtf => "右前顶置声道",
            Self::Ltm => "左中顶置声道",
            Self::Rtm => "右中顶置声道",
            Self::Ltr => "左后顶置声道",
            Self::Rtr => "右后顶置声道",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
            Self::Ls => 4,
            Self::Rs => 5,
            Self::Lw => 6,
            Self::Rw => 7,
            Self::Lrs => 8,
            Self::Rrs => 9,
            Self::Ltf => 10,
            Self::Rtf => 11,
            Self::Ltm => 12,
            Self::Rtm => 13,
            Self::Ltr => 14,
            Self::Rtr => 15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerSize {
    Large,
    Small,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BassMgmtChannelConfig {
    pub role: ChannelRole,
    pub size: SpeakerSize,
    pub redirect_enabled: bool,
    pub redirect_trim_db: f64,
}

impl BassMgmtChannelConfig {
    pub fn small_redirect(role: ChannelRole) -> Self {
        Self {
            role,
            size: SpeakerSize::Small,
            redirect_enabled: true,
            redirect_trim_db: 0.0,
        }
    }

    pub fn large_full_range(role: ChannelRole) -> Self {
        Self {
            role,
            size: SpeakerSize::Large,
            redirect_enabled: false,
            redirect_trim_db: 0.0,
        }
    }

    pub fn lfe_direct() -> Self {
        Self {
            role: ChannelRole::Lfe,
            size: SpeakerSize::Bypass,
            redirect_enabled: false,
            redirect_trim_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverTopology {
    LinkwitzRiley2,
    Butterworth2,
    LinkwitzRiley4,
    Bessel4,
}

impl CrossoverTopology {
    pub fn slope_db_per_oct(self) -> u8 {
        match self {
            Self::LinkwitzRiley2 | Self::Butterworth2 => 12,
            Self::LinkwitzRiley4 | Self::Bessel4 => 24,
        }
    }

    pub fn biquad_section_count(self) -> usize {
        match self {
            Self::LinkwitzRiley2 | Self::Butterworth2 => 1,
            Self::LinkwitzRiley4 | Self::Bessel4 => 2,
        }
    }

    pub fn crossover_gain_db(self) -> f64 {
        match self {
            Self::LinkwitzRiley2 | Self::LinkwitzRiley4 => -6.020599913279624,
            Self::Butterworth2 => -3.010299956639812,
            Self::Bessel4 => -3.010299956639812,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::LinkwitzRiley2 => 0,
            Self::Butterworth2 => 1,
            Self::LinkwitzRiley4 => 2,
            Self::Bessel4 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverSpec {
    pub frequency_hz: f64,
    pub topology: CrossoverTopology,
    pub lfe_lowpass_hz: f64,
    pub lfe_lowpass_enabled: bool,
    pub sample_rate_hz: f64,
}

impl CrossoverSpec {
    pub fn standard_80hz(sample_rate_hz: f64) -> Self {
        Self {
            frequency_hz: DEFAULT_CROSSOVER_HZ,
            topology: CrossoverTopology::LinkwitzRiley4,
            lfe_lowpass_hz: DEFAULT_LFE_LOWPASS_HZ,
            lfe_lowpass_enabled: true,
            sample_rate_hz,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfeGainCompensationMode {
    StandardPlus10Db,
    UnityBypass,
    CustomTrimDb(f64),
}

impl LfeGainCompensationMode {
    pub fn target_boost_db(self) -> f64 {
        match self {
            Self::StandardPlus10Db => STANDARD_LFE_BOOST_DB,
            Self::UnityBypass => 0.0,
            Self::CustomTrimDb(db) => db,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::StandardPlus10Db => 0,
            Self::UnityBypass => 1,
            Self::CustomTrimDb(_) => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedirectSummingStage {
    PreLfePlus10Boost,
    PostLfePlus10Boost,
}

impl RedirectSummingStage {
    pub fn code(self) -> u8 {
        match self {
            Self::PreLfePlus10Boost => 0,
            Self::PostLfePlus10Boost => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeMonitoringSpec {
    pub mode: LfeGainCompensationMode,
    pub headroom_trim_db: f64,
    pub limiter_ceiling_dbfs: f64,
    pub sub_alignment_delay_ms: f64,
}

impl LfeMonitoringSpec {
    pub fn standard_cinema() -> Self {
        Self {
            mode: LfeGainCompensationMode::StandardPlus10Db,
            headroom_trim_db: 0.0,
            limiter_ceiling_dbfs: -1.0,
            sub_alignment_delay_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementConfig {
    pub layout: SurroundLayout,
    pub crossover: CrossoverSpec,
    pub lfe_spec: LfeMonitoringSpec,
    pub summing_stage: RedirectSummingStage,
    pub channels: BTreeMap<ChannelRole, BassMgmtChannelConfig>,
    pub enabled: bool,
}

impl BassManagementConfig {
    pub fn default_for_layout(layout: SurroundLayout, sample_rate_hz: f64) -> Self {
        let mut channels = BTreeMap::new();
        for &role in layout.channels() {
            let entry = if role.is_lfe() {
                BassMgmtChannelConfig::lfe_direct()
            } else {
                BassMgmtChannelConfig::small_redirect(role)
            };
            channels.insert(role, entry);
        }
        Self {
            layout,
            crossover: CrossoverSpec::standard_80hz(sample_rate_hz),
            lfe_spec: LfeMonitoringSpec::standard_cinema(),
            summing_stage: RedirectSummingStage::PreLfePlus10Boost,
            channels,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BassManagementRouteEntry {
    pub source: ChannelRole,
    pub highpass_to_self: bool,
    pub lowpass_to_sub: bool,
    pub sub_send_gain_db: f64,
    pub sub_send_gain_linear: f64,
    pub crossover_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementPlan {
    pub layout: SurroundLayout,
    pub routes: BTreeMap<ChannelRole, BassManagementRouteEntry>,
    pub active_redirect_channels: BTreeSet<ChannelRole>,
    pub large_bypass_channels: BTreeSet<ChannelRole>,
    pub lfe_effective_gain_db: f64,
    pub lfe_effective_gain_linear: f64,
    pub redirect_bus_gain_db: f64,
    pub coherent_sum_peak_db: f64,
    pub headroom_safe: bool,
    pub crossover_point_db: f64,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassMgmtAuditReport {
    pub total_configs: usize,
    pub passed_configs: usize,
    pub failed_configs: usize,
    pub layouts_seen: BTreeSet<SurroundLayout>,
    pub error_counts: BTreeMap<BassMgmtErrorKind, usize>,
    pub failures: Vec<(usize, BassMgmtError)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BassMgmtErrorKind {
    NonFiniteValue,
    InvalidSampleRate,
    CrossoverOutOfRange,
    LfeLowpassOutOfRange,
    NyquistExceeded,
    MissingChannel,
    UnexpectedChannel,
    LfeRedirectForbidden,
    ChannelRoleMismatch,
    TrimOutOfRange,
    CompensationOutOfRange,
    LimiterCeilingInvalid,
    DelayOutOfRange,
    StereoNoLfeTarget,
    CompensationImbalance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BassMgmtError {
    NonFiniteValue {
        field: &'static str,
    },
    InvalidSampleRate {
        sample_rate_millihz: u64,
    },
    CrossoverOutOfRange {
        freq_millihz: u64,
    },
    LfeLowpassOutOfRange {
        freq_millihz: u64,
    },
    NyquistExceeded {
        field: &'static str,
        freq_millihz: u64,
        limit_millihz: u64,
    },
    MissingChannel {
        role: ChannelRole,
    },
    UnexpectedChannel {
        role: ChannelRole,
    },
    LfeRedirectForbidden,
    ChannelRoleMismatch {
        key: ChannelRole,
        entry: ChannelRole,
    },
    TrimOutOfRange {
        role: ChannelRole,
        trim_millidb: i64,
    },
    CompensationOutOfRange {
        comp_millidb: i64,
    },
    LimiterCeilingInvalid {
        ceiling_millidb: i64,
    },
    DelayOutOfRange {
        delay_micros: i64,
    },
    StereoNoLfeTarget,
    CompensationImbalance {
        delta_millidb: i64,
    },
}

impl BassMgmtError {
    pub fn kind(&self) -> BassMgmtErrorKind {
        match self {
            Self::NonFiniteValue { .. } => BassMgmtErrorKind::NonFiniteValue,
            Self::InvalidSampleRate { .. } => BassMgmtErrorKind::InvalidSampleRate,
            Self::CrossoverOutOfRange { .. } => BassMgmtErrorKind::CrossoverOutOfRange,
            Self::LfeLowpassOutOfRange { .. } => BassMgmtErrorKind::LfeLowpassOutOfRange,
            Self::NyquistExceeded { .. } => BassMgmtErrorKind::NyquistExceeded,
            Self::MissingChannel { .. } => BassMgmtErrorKind::MissingChannel,
            Self::UnexpectedChannel { .. } => BassMgmtErrorKind::UnexpectedChannel,
            Self::LfeRedirectForbidden => BassMgmtErrorKind::LfeRedirectForbidden,
            Self::ChannelRoleMismatch { .. } => BassMgmtErrorKind::ChannelRoleMismatch,
            Self::TrimOutOfRange { .. } => BassMgmtErrorKind::TrimOutOfRange,
            Self::CompensationOutOfRange { .. } => BassMgmtErrorKind::CompensationOutOfRange,
            Self::LimiterCeilingInvalid { .. } => BassMgmtErrorKind::LimiterCeilingInvalid,
            Self::DelayOutOfRange { .. } => BassMgmtErrorKind::DelayOutOfRange,
            Self::StereoNoLfeTarget => BassMgmtErrorKind::StereoNoLfeTarget,
            Self::CompensationImbalance { .. } => BassMgmtErrorKind::CompensationImbalance,
        }
    }

    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "参数包含非法数值（NaN 或无穷大）",
            Self::InvalidSampleRate { .. } => "采样率超出允许范围（8 kHz 至 384 kHz）",
            Self::CrossoverOutOfRange { .. } => "低频管理分频点超出允许范围（40 Hz 至 200 Hz）",
            Self::LfeLowpassOutOfRange { .. } => "LFE 低通截止频率超出允许范围（40 Hz 至 160 Hz）",
            Self::NyquistExceeded { .. } => "分频或低通频率超过当前采样率奈奎斯特安全上限",
            Self::MissingChannel { .. } => "声道配置缺少当前环绕声布局要求的固定声道",
            Self::UnexpectedChannel { .. } => "声道配置包含不属于当前环绕声布局的多余声道",
            Self::LfeRedirectForbidden => "禁止将低频效果声道（LFE）作为主声道重定向源",
            Self::ChannelRoleMismatch { .. } => "声道映射键与配置条目的声道角色不一致",
            Self::TrimOutOfRange { .. } => "声道重定向增益微调超出允许范围（-24 dB 至 +12 dB）",
            Self::CompensationOutOfRange { .. } => "LFE 增益补偿超出允许范围（-12 dB 至 +15 dB）",
            Self::LimiterCeilingInvalid { .. } => "低音限幅上限超出允许范围（-24 dBFS 至 0 dBFS）",
            Self::DelayOutOfRange { .. } => "低音炮时间对齐延迟超出允许范围（0 ms 至 30 ms）",
            Self::StereoNoLfeTarget => "2.0 立体声布局不含独立 LFE 声道，无法启用重定向",
            Self::CompensationImbalance { .. } => {
                "重定向求和衰减与 LFE +10 dB 增益补偿未达成零增益平衡"
            }
        }
    }
}

impl fmt::Display for BassMgmtError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BassMgmtError {}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value == 0.0 {
        0.0
    } else {
        value
    }
}

pub fn db_to_linear(db: f64) -> Result<f64, BassMgmtError> {
    if !db.is_finite() {
        return Err(BassMgmtError::NonFiniteValue { field: "db" });
    }
    Ok(sanitize_f64(10.0_f64.powf(db / 20.0)))
}

pub fn linear_to_db(linear: f64) -> Result<f64, BassMgmtError> {
    if !linear.is_finite() {
        return Err(BassMgmtError::NonFiniteValue { field: "linear" });
    }
    let clamped = if linear < MIN_LINEAR_DB_FLOOR {
        MIN_LINEAR_DB_FLOOR
    } else {
        linear
    };
    Ok(sanitize_f64(20.0 * clamped.log10()))
}

pub fn validate_crossover_spec(spec: &CrossoverSpec) -> Result<(), BassMgmtError> {
    if !spec.sample_rate_hz.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "sample_rate_hz",
        });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&spec.sample_rate_hz) {
        return Err(BassMgmtError::InvalidSampleRate {
            sample_rate_millihz: to_nonneg_milli(spec.sample_rate_hz),
        });
    }
    if !spec.frequency_hz.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "frequency_hz",
        });
    }
    if !(MIN_CROSSOVER_HZ..=MAX_CROSSOVER_HZ).contains(&spec.frequency_hz) {
        return Err(BassMgmtError::CrossoverOutOfRange {
            freq_millihz: to_nonneg_milli(spec.frequency_hz),
        });
    }
    if !spec.lfe_lowpass_hz.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "lfe_lowpass_hz",
        });
    }
    if spec.lfe_lowpass_enabled
        && !(MIN_LFE_LOWPASS_HZ..=MAX_LFE_LOWPASS_HZ).contains(&spec.lfe_lowpass_hz)
    {
        return Err(BassMgmtError::LfeLowpassOutOfRange {
            freq_millihz: to_nonneg_milli(spec.lfe_lowpass_hz),
        });
    }
    let limit_hz = spec.sample_rate_hz * NYQUIST_SAFETY_RATIO;
    if spec.frequency_hz > limit_hz {
        return Err(BassMgmtError::NyquistExceeded {
            field: "frequency_hz",
            freq_millihz: to_nonneg_milli(spec.frequency_hz),
            limit_millihz: to_nonneg_milli(limit_hz),
        });
    }
    if spec.lfe_lowpass_enabled && spec.lfe_lowpass_hz > limit_hz {
        return Err(BassMgmtError::NyquistExceeded {
            field: "lfe_lowpass_hz",
            freq_millihz: to_nonneg_milli(spec.lfe_lowpass_hz),
            limit_millihz: to_nonneg_milli(limit_hz),
        });
    }
    Ok(())
}

pub fn validate_lfe_monitoring_spec(spec: &LfeMonitoringSpec) -> Result<f64, BassMgmtError> {
    let target_boost_db = spec.mode.target_boost_db();
    if !target_boost_db.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "mode.target_boost_db",
        });
    }
    if !spec.headroom_trim_db.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "headroom_trim_db",
        });
    }
    if !spec.limiter_ceiling_dbfs.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "limiter_ceiling_dbfs",
        });
    }
    if !spec.sub_alignment_delay_ms.is_finite() {
        return Err(BassMgmtError::NonFiniteValue {
            field: "sub_alignment_delay_ms",
        });
    }
    let effective_db = sanitize_f64(target_boost_db + spec.headroom_trim_db);
    if !(MIN_COMPENSATION_DB..=MAX_COMPENSATION_DB).contains(&effective_db) {
        return Err(BassMgmtError::CompensationOutOfRange {
            comp_millidb: to_signed_milli(effective_db),
        });
    }
    if !(MIN_LIMITER_CEILING_DBFS..=MAX_LIMITER_CEILING_DBFS).contains(&spec.limiter_ceiling_dbfs) {
        return Err(BassMgmtError::LimiterCeilingInvalid {
            ceiling_millidb: to_signed_milli(spec.limiter_ceiling_dbfs),
        });
    }
    if !(0.0..=MAX_SUB_DELAY_MS).contains(&spec.sub_alignment_delay_ms) {
        return Err(BassMgmtError::DelayOutOfRange {
            delay_micros: to_signed_milli(spec.sub_alignment_delay_ms),
        });
    }
    Ok(effective_db)
}

pub fn compute_redirect_summing_attenuation_db(
    summing_stage: RedirectSummingStage,
    lfe_spec: &LfeMonitoringSpec,
) -> Result<f64, BassMgmtError> {
    let effective_lfe_db = validate_lfe_monitoring_spec(lfe_spec)?;
    let attenuation_db = match summing_stage {
        RedirectSummingStage::PreLfePlus10Boost => -effective_lfe_db,
        RedirectSummingStage::PostLfePlus10Boost => 0.0,
    };
    Ok(sanitize_f64(attenuation_db))
}

pub fn compute_lowpass_magnitude_db(
    freq_hz: f64,
    cutoff_hz: f64,
    topology: CrossoverTopology,
) -> Result<f64, BassMgmtError> {
    if !freq_hz.is_finite() || freq_hz <= 0.0 {
        return Err(BassMgmtError::NonFiniteValue { field: "freq_hz" });
    }
    if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 {
        return Err(BassMgmtError::NonFiniteValue { field: "cutoff_hz" });
    }
    let ratio = freq_hz / cutoff_hz;
    let mag_sq = match topology {
        CrossoverTopology::Butterworth2 => 1.0 / (1.0 + ratio.powi(4)),
        CrossoverTopology::LinkwitzRiley2 => {
            let one_pole = 1.0 / (1.0 + ratio.powi(2));
            one_pole * one_pole
        }
        CrossoverTopology::LinkwitzRiley4 => {
            let bw2 = 1.0 / (1.0 + ratio.powi(4));
            bw2 * bw2
        }
        CrossoverTopology::Bessel4 => {
            let s = ratio * 2.1139176749;
            let num = 105.0;
            let real = num - 45.0 * s * s + s.powi(4);
            let imag = 105.0 * s - 10.0 * s.powi(3);
            (num * num) / (real * real + imag * imag)
        }
    };
    let mag = mag_sq.sqrt();
    linear_to_db(mag)
}

pub fn build_bass_management_plan(
    config: &BassManagementConfig,
) -> Result<BassManagementPlan, BassMgmtError> {
    validate_crossover_spec(&config.crossover)?;
    let lfe_effective_gain_db = validate_lfe_monitoring_spec(&config.lfe_spec)?;
    let lfe_effective_gain_linear = db_to_linear(lfe_effective_gain_db)?;
    let redirect_bus_gain_db =
        compute_redirect_summing_attenuation_db(config.summing_stage, &config.lfe_spec)?;

    let expected_set: BTreeSet<ChannelRole> = config.layout.channels().iter().copied().collect();
    for &role in &expected_set {
        if !config.channels.contains_key(&role) {
            return Err(BassMgmtError::MissingChannel { role });
        }
    }
    for (&key, entry) in &config.channels {
        if !expected_set.contains(&key) {
            return Err(BassMgmtError::UnexpectedChannel { role: key });
        }
        if key != entry.role {
            return Err(BassMgmtError::ChannelRoleMismatch {
                key,
                entry: entry.role,
            });
        }
        if !entry.redirect_trim_db.is_finite() {
            return Err(BassMgmtError::NonFiniteValue {
                field: "redirect_trim_db",
            });
        }
        if !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&entry.redirect_trim_db) {
            return Err(BassMgmtError::TrimOutOfRange {
                role: key,
                trim_millidb: to_signed_milli(entry.redirect_trim_db),
            });
        }
        if key.is_lfe() && entry.redirect_enabled {
            return Err(BassMgmtError::LfeRedirectForbidden);
        }
    }

    let any_redirect_requested = config
        .channels
        .values()
        .any(|ch| !ch.role.is_lfe() && ch.redirect_enabled && ch.size == SpeakerSize::Small);
    if config.enabled && !config.layout.has_lfe() && any_redirect_requested {
        return Err(BassMgmtError::StereoNoLfeTarget);
    }

    let mut routes = BTreeMap::new();
    let mut active_redirect_channels = BTreeSet::new();
    let mut large_bypass_channels = BTreeSet::new();
    let mut coherent_linear_sum = 0.0;

    for (&role, ch) in &config.channels {
        let should_redirect = config.enabled
            && config.layout.has_lfe()
            && !role.is_lfe()
            && ch.redirect_enabled
            && ch.size == SpeakerSize::Small;

        let (sub_send_gain_db, sub_send_gain_linear) = if should_redirect {
            let total_db = sanitize_f64(redirect_bus_gain_db + ch.redirect_trim_db);
            let lin = db_to_linear(total_db)?;
            active_redirect_channels.insert(role);
            coherent_linear_sum += lin;
            (total_db, lin)
        } else {
            if !role.is_lfe() {
                large_bypass_channels.insert(role);
            }
            (0.0, 0.0)
        };

        routes.insert(
            role,
            BassManagementRouteEntry {
                source: role,
                highpass_to_self: should_redirect,
                lowpass_to_sub: should_redirect,
                sub_send_gain_db,
                sub_send_gain_linear,
                crossover_hz: if should_redirect {
                    config.crossover.frequency_hz
                } else {
                    0.0
                },
            },
        );
    }

    let coherent_sum_peak_db = if coherent_linear_sum > 0.0 {
        let boost_after_sum = match config.summing_stage {
            RedirectSummingStage::PreLfePlus10Boost => lfe_effective_gain_db,
            RedirectSummingStage::PostLfePlus10Boost => 0.0,
        };
        sanitize_f64(linear_to_db(coherent_linear_sum)? + boost_after_sum)
    } else {
        0.0
    };

    let headroom_safe = coherent_sum_peak_db <= config.lfe_spec.limiter_ceiling_dbfs + EPSILON_DB
        || active_redirect_channels.is_empty();

    let crossover_point_db = config.crossover.topology.crossover_gain_db();
    let fingerprint_fnv1a64 =
        compute_plan_fingerprint(config, &routes, lfe_effective_gain_db, redirect_bus_gain_db);

    Ok(BassManagementPlan {
        layout: config.layout,
        routes,
        active_redirect_channels,
        large_bypass_channels,
        lfe_effective_gain_db,
        lfe_effective_gain_linear,
        redirect_bus_gain_db,
        coherent_sum_peak_db,
        headroom_safe,
        crossover_point_db,
        fingerprint_fnv1a64,
    })
}

pub fn verify_lfe_compensation_balance(
    plan: &BassManagementPlan,
    summing_stage: RedirectSummingStage,
    tolerance_db: f64,
) -> Result<(), BassMgmtError> {
    if !tolerance_db.is_finite() || tolerance_db < 0.0 {
        return Err(BassMgmtError::NonFiniteValue {
            field: "tolerance_db",
        });
    }
    let post_stage_gain_db = match summing_stage {
        RedirectSummingStage::PreLfePlus10Boost => plan.lfe_effective_gain_db,
        RedirectSummingStage::PostLfePlus10Boost => 0.0,
    };
    let residual_db = sanitize_f64(plan.redirect_bus_gain_db + post_stage_gain_db);
    if residual_db.abs() > tolerance_db {
        return Err(BassMgmtError::CompensationImbalance {
            delta_millidb: to_signed_milli(residual_db),
        });
    }
    Ok(())
}

pub fn audit_bass_management_batch(configs: &[BassManagementConfig]) -> BassMgmtAuditReport {
    let mut passed_configs = 0usize;
    let mut failed_configs = 0usize;
    let mut layouts_seen = BTreeSet::new();
    let mut error_counts = BTreeMap::new();
    let mut failures = Vec::new();

    for (idx, cfg) in configs.iter().enumerate() {
        layouts_seen.insert(cfg.layout);
        match build_bass_management_plan(cfg) {
            Ok(_) => {
                passed_configs += 1;
            }
            Err(err) => {
                failed_configs += 1;
                let counter = error_counts.entry(err.kind()).or_insert(0usize);
                *counter += 1;
                failures.push((idx, err));
            }
        }
    }

    BassMgmtAuditReport {
        total_configs: configs.len(),
        passed_configs,
        failed_configs,
        layouts_seen,
        error_counts,
        failures,
    }
}

fn compute_plan_fingerprint(
    config: &BassManagementConfig,
    routes: &BTreeMap<ChannelRole, BassManagementRouteEntry>,
    lfe_effective_gain_db: f64,
    redirect_bus_gain_db: f64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_byte(hash, config.layout.channel_count() as u8);
    hash = fnv1a_byte(hash, u8::from(config.enabled));
    hash = fnv1a_byte(hash, config.crossover.topology.code());
    hash = fnv1a_byte(hash, config.lfe_spec.mode.code());
    hash = fnv1a_byte(hash, config.summing_stage.code());
    hash = fnv1a_u64(hash, config.crossover.frequency_hz.to_bits());
    hash = fnv1a_u64(hash, config.crossover.lfe_lowpass_hz.to_bits());
    hash = fnv1a_u64(hash, config.crossover.sample_rate_hz.to_bits());
    hash = fnv1a_u64(hash, lfe_effective_gain_db.to_bits());
    hash = fnv1a_u64(hash, redirect_bus_gain_db.to_bits());
    for (role, route) in routes {
        hash = fnv1a_byte(hash, role.code());
        hash = fnv1a_byte(hash, u8::from(route.highpass_to_self));
        hash = fnv1a_byte(hash, u8::from(route.lowpass_to_sub));
        hash = fnv1a_u64(hash, route.sub_send_gain_db.to_bits());
        hash = fnv1a_u64(hash, route.crossover_hz.to_bits());
    }
    hash
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn to_nonneg_milli(val: f64) -> u64 {
    if !val.is_finite() || val <= 0.0 {
        0
    } else {
        (val * 1000.0).round() as u64
    }
}

fn to_signed_milli(val: f64) -> i64 {
    if !val.is_finite() {
        0
    } else {
        (val * 1000.0).round() as i64
    }
}

#[cfg(test)]
mod tests;
