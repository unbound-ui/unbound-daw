use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

fn clamp_f64(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn db_to_lin(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn lin_to_db(lin: f64) -> f64 {
    20.0 * lin.max(1.0e-12).log10()
}

fn wrap_deg(deg: f64) -> f64 {
    let mut w = (deg + 180.0) % 360.0;
    if w < 0.0 {
        w += 360.0;
    }
    w - 180.0
}

fn c_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn c_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let d = b.0 * b.0 + b.1 * b.1;
    if d <= 1.0e-24 {
        (0.0, 0.0)
    } else {
        ((a.0 * b.0 + a.1 * b.1) / d, (a.1 * b.0 - a.0 * b.1) / d)
    }
}

fn c_abs(a: (f64, f64)) -> f64 {
    (a.0 * a.0 + a.1 * a.1).sqrt()
}

fn chk_sr(sr: f64) -> Result<(), BassManagementError> {
    if !(8000.0..=384000.0).contains(&sr) || !sr.is_finite() {
        return Err(BassManagementError::InvalidSampleRate { rate_hz: sr });
    }
    Ok(())
}

fn chk_q(q: f64) -> Result<(), BassManagementError> {
    if !(0.05..=20.0).contains(&q) || !q.is_finite() {
        return Err(BassManagementError::InvalidQFactor { q_factor: q });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum BassManagementError {
    InvalidSampleRate {
        rate_hz: f64,
    },
    InvalidCrossoverFrequency {
        freq_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    InvalidLfeLowPassFrequency {
        freq_hz: f64,
    },
    InvalidSubsonicFrequency {
        subsonic_hz: f64,
        crossover_hz: f64,
    },
    AsymmetricSlopeNotAllowed {
        hp_db_per_oct: u16,
        lp_db_per_oct: u16,
    },
    InvalidChannelParam {
        channel: ChannelRole,
        field: &'static str,
        value: f64,
    },
    InvalidEnvironment {
        field: &'static str,
        value: f64,
    },
    InvalidRoomDimension {
        axis: &'static str,
        meters: f64,
    },
    InvalidLimiterConfig {
        reason: String,
    },
    MissingChannelConfig {
        channel: ChannelRole,
    },
    NoSubwooferAvailable {
        layout: SurroundLayout,
    },
    InvalidRouteTarget {
        source: ChannelRole,
        target: ChannelRole,
    },
    DuplicateRoute {
        source: ChannelRole,
        target: ChannelRole,
    },
    FeedbackRouteDetected {
        channel: ChannelRole,
    },
    UnstableFilter {
        label: String,
    },
    InvalidQFactor {
        q_factor: f64,
    },
    EmptyFrequencyGrid,
    ReferenceChannelMissing {
        channel: ChannelRole,
    },
}

impl fmt::Display for BassManagementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "无效采样率：{rate_hz} Hz（需在 8000~384000 Hz）")
            }
            Self::InvalidCrossoverFrequency {
                freq_hz,
                min_hz,
                max_hz,
            } => {
                write!(f, "无效分频频率：{freq_hz} Hz（需在 {min_hz}~{max_hz} Hz）")
            }
            Self::InvalidLfeLowPassFrequency { freq_hz } => {
                write!(f, "无效 LFE 低通频率：{freq_hz} Hz（需在 40~250 Hz）")
            }
            Self::InvalidSubsonicFrequency {
                subsonic_hz,
                crossover_hz,
            } => {
                write!(
                    f,
                    "无效次声频率：{subsonic_hz} Hz（需在 10~60 Hz 且低于 {crossover_hz} Hz）"
                )
            }
            Self::AsymmetricSlopeNotAllowed {
                hp_db_per_oct,
                lp_db_per_oct,
            } => {
                write!(
                    f,
                    "禁止非对称斜率：高通 {hp_db_per_oct} vs 低通 {lp_db_per_oct} dB/oct"
                )
            }
            Self::InvalidChannelParam {
                channel,
                field,
                value,
            } => {
                write!(f, "声道 {} 参数 {field} 无效：{value}", channel.label_zh())
            }
            Self::InvalidEnvironment { field, value } => {
                write!(f, "环境参数 {field} 无效：{value}")
            }
            Self::InvalidRoomDimension { axis, meters } => {
                write!(f, "房间尺寸 {axis} 无效：{meters} m（需在 1~100 m）")
            }
            Self::InvalidLimiterConfig { reason } => write!(f, "限幅器配置无效：{reason}"),
            Self::MissingChannelConfig { channel } => {
                write!(f, "缺少声道 {} 配置", channel.label_zh())
            }
            Self::NoSubwooferAvailable { layout } => {
                write!(f, "布局 {} 无可用超低音声道", layout.label_zh())
            }
            Self::InvalidRouteTarget { source, target } => {
                write!(
                    f,
                    "路由目标无效：{} -> {}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::DuplicateRoute { source, target } => {
                write!(
                    f,
                    "重复重定向路由：{} -> {}",
                    source.label_zh(),
                    target.label_zh()
                )
            }
            Self::FeedbackRouteDetected { channel } => {
                write!(f, "检测到自环反馈路由：{}", channel.label_zh())
            }
            Self::UnstableFilter { label } => write!(f, "滤波器级联 {label} 存在不稳定极点"),
            Self::InvalidQFactor { q_factor } => {
                write!(f, "无效品质因数 Q：{q_factor}（需在 0.05~20.0）")
            }
            Self::EmptyFrequencyGrid => write!(f, "频响采样网格不能为空"),
            Self::ReferenceChannelMissing { channel } => {
                write!(f, "对齐基准声道 {} 缺失", channel.label_zh())
            }
        }
    }
}

impl Error for BassManagementError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticItem {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub channel: Option<ChannelRole>,
    pub message: String,
    pub measured_value: Option<f64>,
    pub limit_value: Option<f64>,
}

impl DiagnosticItem {
    pub fn new(
        code: &str,
        severity: DiagnosticSeverity,
        channel: Option<ChannelRole>,
        message: String,
        measured_value: Option<f64>,
        limit_value: Option<f64>,
    ) -> Self {
        Self {
            code: code.into(),
            severity,
            channel,
            message,
            measured_value,
            limit_value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceReport {
    pub passed: bool,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub items: Vec<DiagnosticItem>,
}

impl ComplianceReport {
    pub fn from_items(items: Vec<DiagnosticItem>) -> Self {
        let mut critical_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        for i in &items {
            match i.severity {
                DiagnosticSeverity::Critical => critical_count += 1,
                DiagnosticSeverity::Warning => warning_count += 1,
                DiagnosticSeverity::Info => info_count += 1,
            }
        }
        Self {
            passed: critical_count == 0,
            critical_count,
            warning_count,
            info_count,
            items,
        }
    }

    pub fn has_code(&self, code: &str) -> bool {
        self.items.iter().any(|i| i.code == code)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelRole {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
    Ltm,
    Rtm,
    Lw,
    Rw,
    AuxSub1,
    AuxSub2,
}

impl ChannelRole {
    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }
    pub fn is_sub_output(self) -> bool {
        matches!(self, Self::Lfe | Self::AuxSub1 | Self::AuxSub2)
    }
    pub fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr | Self::Ltm | Self::Rtm
        )
    }
    pub fn is_front(self) -> bool {
        matches!(self, Self::L | Self::R | Self::C | Self::Lw | Self::Rw)
    }
    pub fn is_surround(self) -> bool {
        matches!(self, Self::Ls | Self::Rs | Self::Lrs | Self::Rrs)
    }
    pub fn is_bed(self) -> bool {
        !self.is_sub_output() && !self.is_height()
    }

    pub fn short_code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::AuxSub1 => "Sub2",
            Self::AuxSub2 => "Sub3",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前置(L)",
            Self::R => "右前置(R)",
            Self::C => "中置(C)",
            Self::Lfe => "低频效果(LFE)",
            Self::Ls => "左环绕(Ls)",
            Self::Rs => "右环绕(Rs)",
            Self::Lrs => "左后环绕(Lrs)",
            Self::Rrs => "右后环绕(Rrs)",
            Self::Ltf => "左前天空(Ltf)",
            Self::Rtf => "右前天空(Rtf)",
            Self::Ltr => "左后天空(Ltr)",
            Self::Rtr => "右后天空(Rtr)",
            Self::Ltm => "左中天空(Ltm)",
            Self::Rtm => "右中天空(Rtm)",
            Self::Lw => "左宽(Lw)",
            Self::Rw => "右宽(Rw)",
            Self::AuxSub1 => "辅助超低音1(Sub2)",
            Self::AuxSub2 => "辅助超低音2(Sub3)",
        }
    }

    pub fn all_roles() -> Vec<Self> {
        use ChannelRole::*;
        vec![
            L, R, C, Lfe, Ls, Rs, Lrs, Rrs, Ltf, Rtf, Ltr, Rtr, Ltm, Rtm, Lw, Rw, AuxSub1, AuxSub2,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurroundLayout {
    Stereo20,
    Layout21,
    Layout51,
    Layout71,
    Atmos514,
    Atmos714,
    Atmos724,
    Atmos916,
}

impl SurroundLayout {
    pub fn channel_roles(self) -> Vec<ChannelRole> {
        use ChannelRole::*;
        match self {
            Self::Stereo20 => vec![L, R],
            Self::Layout21 => vec![L, R, Lfe],
            Self::Layout51 => vec![L, R, C, Lfe, Ls, Rs],
            Self::Layout71 => vec![L, R, C, Lfe, Ls, Rs, Lrs, Rrs],
            Self::Atmos514 => vec![L, R, C, Lfe, Ls, Rs, Ltf, Rtf, Ltr, Rtr],
            Self::Atmos714 => vec![L, R, C, Lfe, Ls, Rs, Lrs, Rrs, Ltf, Rtf, Ltr, Rtr],
            Self::Atmos724 => vec![L, R, C, Lfe, AuxSub1, Ls, Rs, Lrs, Rrs, Ltf, Rtf, Ltr, Rtr],
            Self::Atmos916 => vec![
                L, R, C, Lfe, Ls, Rs, Lrs, Rrs, Lw, Rw, Ltf, Rtf, Ltm, Rtm, Ltr, Rtr,
            ],
        }
    }

    pub fn sub_outputs(self) -> Vec<ChannelRole> {
        self.channel_roles()
            .into_iter()
            .filter(|r| r.is_sub_output())
            .collect()
    }
    pub fn sub_count(self) -> usize {
        self.sub_outputs().len()
    }
    pub fn has_lfe(self) -> bool {
        self.channel_roles().iter().any(|r| r.is_lfe())
    }
    pub fn bed_count(self) -> usize {
        self.channel_roles().iter().filter(|r| r.is_bed()).count()
    }
    pub fn height_count(self) -> usize {
        self.channel_roles()
            .iter()
            .filter(|r| r.is_height())
            .count()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0 立体声",
            Self::Layout21 => "2.1 立体声加超低音",
            Self::Layout51 => "5.1 环绕声",
            Self::Layout71 => "7.1 环绕声",
            Self::Atmos514 => "5.1.4 杜比全景声",
            Self::Atmos714 => "7.1.4 杜比全景声",
            Self::Atmos724 => "7.2.4 双超低音全景声",
            Self::Atmos916 => "9.1.6 杜比全景声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerSizeClass {
    LargeFullRange,
    MediumBookshelf,
    SmallSatellite,
    CompactCeiling,
    Subwoofer,
}

impl SpeakerSizeClass {
    pub fn recommended_crossover_hz(self) -> f64 {
        match self {
            Self::LargeFullRange => 60.0,
            Self::MediumBookshelf => 80.0,
            Self::SmallSatellite => 100.0,
            Self::CompactCeiling => 120.0,
            Self::Subwoofer => 80.0,
        }
    }

    pub fn natural_rolloff_hz(self) -> f64 {
        match self {
            Self::LargeFullRange => 38.0,
            Self::MediumBookshelf => 55.0,
            Self::SmallSatellite => 85.0,
            Self::CompactCeiling => 105.0,
            Self::Subwoofer => 22.0,
        }
    }

    pub fn requires_redirection(self) -> bool {
        !matches!(self, Self::Subwoofer)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LargeFullRange => "大型全频落地箱",
            Self::MediumBookshelf => "中型书架监听箱",
            Self::SmallSatellite => "小型卫星环绕箱",
            Self::CompactCeiling => "紧凑型吸顶天空箱",
            Self::Subwoofer => "有源超低音音箱",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelConfig {
    pub role: ChannelRole,
    pub size_class: SpeakerSizeClass,
    pub distance_m: f64,
    pub trim_db: f64,
    pub polarity_inverted: bool,
    pub bypass_bass_management: bool,
    pub custom_crossover_hz: Option<f64>,
    pub delay_offset_ms: f64,
}

impl ChannelConfig {
    pub fn default_for_role(role: ChannelRole) -> Self {
        let size_class = if role.is_sub_output() {
            SpeakerSizeClass::Subwoofer
        } else if role.is_height() {
            SpeakerSizeClass::CompactCeiling
        } else if role.is_surround() {
            SpeakerSizeClass::SmallSatellite
        } else {
            SpeakerSizeClass::MediumBookshelf
        };
        Self {
            role,
            size_class,
            distance_m: 3.0,
            trim_db: 0.0,
            polarity_inverted: false,
            bypass_bass_management: false,
            custom_crossover_hz: None,
            delay_offset_ms: 0.0,
        }
    }

    pub fn effective_crossover_hz(&self, global_hz: f64) -> f64 {
        self.custom_crossover_hz.unwrap_or(global_hz)
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        if !(0.0..=50.0).contains(&self.distance_m) || !self.distance_m.is_finite() {
            return Err(BassManagementError::InvalidChannelParam {
                channel: self.role,
                field: "距离(distance_m)",
                value: self.distance_m,
            });
        }
        if !(-24.0..=24.0).contains(&self.trim_db) || !self.trim_db.is_finite() {
            return Err(BassManagementError::InvalidChannelParam {
                channel: self.role,
                field: "增益微调(trim_db)",
                value: self.trim_db,
            });
        }
        if !(-100.0..=100.0).contains(&self.delay_offset_ms) || !self.delay_offset_ms.is_finite() {
            return Err(BassManagementError::InvalidChannelParam {
                channel: self.role,
                field: "延时偏移(delay_offset_ms)",
                value: self.delay_offset_ms,
            });
        }
        if let Some(hz) = self.custom_crossover_hz
            && (!(30.0..=250.0).contains(&hz) || !hz.is_finite())
        {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                freq_hz: hz,
                min_hz: 30.0,
                max_hz: 250.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossoverTopology {
    Butterworth,
    LinkwitzRiley,
    Bessel,
    ChebyshevType1,
    LinearPhaseFir,
}

impl CrossoverTopology {
    pub fn is_phase_coherent(self) -> bool {
        matches!(self, Self::LinkwitzRiley | Self::LinearPhaseFir)
    }

    pub fn attenuation_at_fc_db(self) -> f64 {
        match self {
            Self::Butterworth => -3.01,
            Self::LinkwitzRiley | Self::LinearPhaseFir => -6.02,
            Self::Bessel => -4.77,
            Self::ChebyshevType1 => -1.50,
        }
    }

    pub fn group_delay_factor(self) -> f64 {
        match self {
            Self::Bessel => 0.72,
            Self::Butterworth => 1.0,
            Self::LinkwitzRiley => 1.18,
            Self::ChebyshevType1 => 1.45,
            Self::LinearPhaseFir => 2.5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Butterworth => "巴特沃斯(Butterworth)",
            Self::LinkwitzRiley => "林奎茨-莱利(Linkwitz-Riley)",
            Self::Bessel => "贝塞尔(Bessel)",
            Self::ChebyshevType1 => "切比雪夫I型(Chebyshev I)",
            Self::LinearPhaseFir => "线性相位FIR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlopeOrder {
    Db6PerOct,
    Db12PerOct,
    Db18PerOct,
    Db24PerOct,
    Db36PerOct,
    Db48PerOct,
}

impl SlopeOrder {
    pub fn order(self) -> usize {
        match self {
            Self::Db6PerOct => 1,
            Self::Db12PerOct => 2,
            Self::Db18PerOct => 3,
            Self::Db24PerOct => 4,
            Self::Db36PerOct => 6,
            Self::Db48PerOct => 8,
        }
    }

    pub fn db_per_oct(self) -> u16 {
        (self.order() as u16) * 6
    }
    pub fn biquad_stages(self) -> usize {
        self.order().div_ceil(2)
    }
    pub fn has_first_order_stage(self) -> bool {
        !self.order().is_multiple_of(2)
    }
    pub fn phase_shift_at_fc_deg(self) -> f64 {
        (self.order() as f64) * 90.0
    }
    pub fn requires_polarity_flip_for_lr(self) -> bool {
        matches!(self, Self::Db12PerOct | Self::Db36PerOct)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Db6PerOct => "1阶 6 dB/oct",
            Self::Db12PerOct => "2阶 12 dB/oct",
            Self::Db18PerOct => "3阶 18 dB/oct",
            Self::Db24PerOct => "4阶 24 dB/oct",
            Self::Db36PerOct => "6阶 36 dB/oct",
            Self::Db48PerOct => "8阶 48 dB/oct",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StandardPreset {
    CinemaSmpte,
    DolbyAtmosHome,
    Thx80Hz,
    MusicMastering,
    BroadcastItu,
    CompactNearfield,
}

impl StandardPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CinemaSmpte => "SMPTE 影院参考规范",
            Self::DolbyAtmosHome => "杜比全景声家庭规范",
            Self::Thx80Hz => "THX 80 Hz 经典规范",
            Self::MusicMastering => "音乐母带精确规范",
            Self::BroadcastItu => "ITU 广播电视规范",
            Self::CompactNearfield => "近场小型桌面规范",
        }
    }

    pub fn build_crossover_spec(self) -> CrossoverSpec {
        let base = CrossoverSpec {
            topology: CrossoverTopology::LinkwitzRiley,
            high_pass_slope: SlopeOrder::Db24PerOct,
            low_pass_slope: SlopeOrder::Db24PerOct,
            frequency_hz: 80.0,
            lfe_low_pass_hz: 120.0,
            lfe_low_pass_slope: SlopeOrder::Db24PerOct,
            lfe_gain_offset_db: 10.0,
            lfe_low_pass_enabled: true,
            subsonic_filter_hz: 20.0,
            subsonic_enabled: true,
            passband_ripple_db: 0.5,
            asymmetric_allowed: false,
        };
        match self {
            Self::CinemaSmpte => base,
            Self::DolbyAtmosHome => CrossoverSpec {
                subsonic_filter_hz: 18.0,
                asymmetric_allowed: true,
                ..base
            },
            Self::Thx80Hz => CrossoverSpec {
                high_pass_slope: SlopeOrder::Db12PerOct,
                asymmetric_allowed: true,
                ..base
            },
            Self::MusicMastering => CrossoverSpec {
                topology: CrossoverTopology::LinearPhaseFir,
                frequency_hz: 60.0,
                lfe_low_pass_hz: 90.0,
                lfe_gain_offset_db: 0.0,
                subsonic_filter_hz: 15.0,
                subsonic_enabled: false,
                passband_ripple_db: 0.25,
                ..base
            },
            Self::BroadcastItu => CrossoverSpec {
                topology: CrossoverTopology::Butterworth,
                high_pass_slope: SlopeOrder::Db18PerOct,
                low_pass_slope: SlopeOrder::Db18PerOct,
                lfe_low_pass_slope: SlopeOrder::Db18PerOct,
                subsonic_filter_hz: 25.0,
                ..base
            },
            Self::CompactNearfield => CrossoverSpec {
                frequency_hz: 100.0,
                subsonic_filter_hz: 28.0,
                asymmetric_allowed: true,
                ..base
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossoverSpec {
    pub topology: CrossoverTopology,
    pub high_pass_slope: SlopeOrder,
    pub low_pass_slope: SlopeOrder,
    pub frequency_hz: f64,
    pub lfe_low_pass_hz: f64,
    pub lfe_low_pass_slope: SlopeOrder,
    pub lfe_gain_offset_db: f64,
    pub lfe_low_pass_enabled: bool,
    pub subsonic_filter_hz: f64,
    pub subsonic_enabled: bool,
    pub passband_ripple_db: f64,
    pub asymmetric_allowed: bool,
}

impl CrossoverSpec {
    pub fn is_symmetric(&self) -> bool {
        self.high_pass_slope == self.low_pass_slope
    }

    pub fn recommended_sub_polarity_inversion(&self) -> bool {
        if !self.is_symmetric() {
            return false;
        }
        match self.topology {
            CrossoverTopology::LinkwitzRiley => {
                self.high_pass_slope.requires_polarity_flip_for_lr()
            }
            CrossoverTopology::Butterworth | CrossoverTopology::Bessel => {
                matches!(self.high_pass_slope, SlopeOrder::Db12PerOct)
            }
            CrossoverTopology::ChebyshevType1 | CrossoverTopology::LinearPhaseFir => false,
        }
    }

    pub fn estimated_group_delay_ms(&self) -> f64 {
        let period_ms = 1000.0 / self.frequency_hz.max(1.0);
        let avg_ord = 0.5 * ((self.high_pass_slope.order() + self.low_pass_slope.order()) as f64);
        period_ms * (avg_ord / (2.0 * PI)) * self.topology.group_delay_factor()
    }

    pub fn validate(&self, sr: f64) -> Result<(), BassManagementError> {
        chk_sr(sr)?;
        let max_fc = (sr * 0.25).min(250.0);
        if !(30.0..=max_fc).contains(&self.frequency_hz) || !self.frequency_hz.is_finite() {
            return Err(BassManagementError::InvalidCrossoverFrequency {
                freq_hz: self.frequency_hz,
                min_hz: 30.0,
                max_hz: max_fc,
            });
        }
        if !(40.0..=250.0).contains(&self.lfe_low_pass_hz) || !self.lfe_low_pass_hz.is_finite() {
            return Err(BassManagementError::InvalidLfeLowPassFrequency {
                freq_hz: self.lfe_low_pass_hz,
            });
        }
        if self.subsonic_enabled
            && (!(10.0..=60.0).contains(&self.subsonic_filter_hz)
                || self.subsonic_filter_hz >= self.frequency_hz
                || !self.subsonic_filter_hz.is_finite())
        {
            return Err(BassManagementError::InvalidSubsonicFrequency {
                subsonic_hz: self.subsonic_filter_hz,
                crossover_hz: self.frequency_hz,
            });
        }
        if !self.asymmetric_allowed && !self.is_symmetric() {
            return Err(BassManagementError::AsymmetricSlopeNotAllowed {
                hp_db_per_oct: self.high_pass_slope.db_per_oct(),
                lp_db_per_oct: self.low_pass_slope.db_per_oct(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterSectionKind {
    FirstOrderLowPass,
    FirstOrderHighPass,
    SecondOrderLowPass,
    SecondOrderHighPass,
    FirstOrderAllPass,
    SecondOrderAllPass,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    pub z1: f64,
    pub z2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub kind: FilterSectionKind,
    pub center_hz: f64,
    pub q_factor: f64,
}

impl BiquadCoeffs {
    pub fn is_stable(&self) -> bool {
        let fin = self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite();
        fin && self.a2.abs() < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn complex_response(&self, freq_hz: f64, sr: f64) -> (f64, f64) {
        let w = 2.0 * PI * clamp_f64(freq_hz, 0.001, sr * 0.499) / sr;
        let z1 = (w.cos(), -w.sin());
        let z2 = ((2.0 * w).cos(), -(2.0 * w).sin());
        c_div(
            (
                self.b0 + self.b1 * z1.0 + self.b2 * z2.0,
                self.b1 * z1.1 + self.b2 * z2.1,
            ),
            (
                1.0 + self.a1 * z1.0 + self.a2 * z2.0,
                self.a1 * z1.1 + self.a2 * z2.1,
            ),
        )
    }

    pub fn magnitude_response_db(&self, freq_hz: f64, sr: f64) -> f64 {
        lin_to_db(c_abs(self.complex_response(freq_hz, sr)))
    }

    pub fn phase_response_rad(&self, freq_hz: f64, sr: f64) -> f64 {
        let r = self.complex_response(freq_hz, sr);
        r.1.atan2(r.0)
    }

    pub fn group_delay_ms(&self, freq_hz: f64, sr: f64) -> f64 {
        let df = (freq_hz * 0.002).max(0.05);
        let (f_lo, f_hi) = ((freq_hz - df).max(0.5), (freq_hz + df).min(sr * 0.495));
        let dw = 2.0 * PI * (f_hi - f_lo) / sr;
        if dw <= 1.0e-12 {
            return 0.0;
        }
        let mut dp = self.phase_response_rad(f_hi, sr) - self.phase_response_rad(f_lo, sr);
        while dp > PI {
            dp -= 2.0 * PI;
        }
        while dp < -PI {
            dp += 2.0 * PI;
        }
        (-dp / dw) * 1000.0 / sr
    }

    pub fn process_sample(&self, x: f64, st: &mut BiquadState) -> f64 {
        let y = self.b0 * x + st.z1;
        st.z1 = self.b1 * x - self.a1 * y + st.z2;
        st.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilterCascade {
    pub sections: Vec<BiquadCoeffs>,
    pub label: String,
    pub polarity_inverted: bool,
}

impl FilterCascade {
    pub fn stage_count(&self) -> usize {
        self.sections.len()
    }
    pub fn is_stable(&self) -> bool {
        self.sections.iter().all(|s| s.is_stable())
    }

    pub fn complex_response(&self, freq_hz: f64, sr: f64) -> (f64, f64) {
        let mut acc = if self.polarity_inverted {
            (-1.0, 0.0)
        } else {
            (1.0, 0.0)
        };
        for s in &self.sections {
            acc = c_mul(acc, s.complex_response(freq_hz, sr));
        }
        acc
    }

    pub fn magnitude_db(&self, freq_hz: f64, sr: f64) -> f64 {
        lin_to_db(c_abs(self.complex_response(freq_hz, sr)))
    }

    pub fn phase_deg(&self, freq_hz: f64, sr: f64) -> f64 {
        let r = self.complex_response(freq_hz, sr);
        r.1.atan2(r.0).to_degrees()
    }

    pub fn group_delay_ms(&self, freq_hz: f64, sr: f64) -> f64 {
        self.sections
            .iter()
            .map(|s| s.group_delay_ms(freq_hz, sr))
            .sum()
    }

    pub fn process_buffer(&self, input: &[f64]) -> Vec<f64> {
        let mut states = vec![BiquadState::default(); self.sections.len()];
        let sign = if self.polarity_inverted { -1.0 } else { 1.0 };
        input
            .iter()
            .map(|&x| {
                let mut v = x;
                for (sec, st) in self.sections.iter().zip(states.iter_mut()) {
                    v = sec.process_sample(v, st);
                }
                v * sign
            })
            .collect()
    }
}

pub fn design_first_order_filter(
    kind: FilterSectionKind,
    freq_hz: f64,
    sr: f64,
) -> Result<BiquadCoeffs, BassManagementError> {
    chk_sr(sr)?;
    let k = (PI * clamp_f64(freq_hz, 5.0, sr * 0.45) / sr).tan();
    let n = 1.0 / (1.0 + k);
    let a1 = (k - 1.0) * n;
    let (b0, b1) = match kind {
        FilterSectionKind::FirstOrderHighPass => (n, -n),
        FilterSectionKind::FirstOrderAllPass => (a1, 1.0),
        _ => (k * n, k * n),
    };
    Ok(BiquadCoeffs {
        b0,
        b1,
        b2: 0.0,
        a1,
        a2: 0.0,
        kind,
        center_hz: freq_hz,
        q_factor: 0.5,
    })
}

pub fn design_second_order_filter(
    kind: FilterSectionKind,
    freq_hz: f64,
    q: f64,
    sr: f64,
) -> Result<BiquadCoeffs, BassManagementError> {
    chk_sr(sr)?;
    chk_q(q)?;
    let w = 2.0 * PI * clamp_f64(freq_hz, 5.0, sr * 0.45) / sr;
    let cs = w.cos();
    let alpha = w.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = match kind {
        FilterSectionKind::SecondOrderHighPass => ((1.0 + cs) * 0.5, -(1.0 + cs), (1.0 + cs) * 0.5),
        FilterSectionKind::SecondOrderAllPass => (1.0 - alpha, -2.0 * cs, 1.0 + alpha),
        _ => ((1.0 - cs) * 0.5, 1.0 - cs, (1.0 - cs) * 0.5),
    };
    Ok(BiquadCoeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: (-2.0 * cs) / a0,
        a2: (1.0 - alpha) / a0,
        kind,
        center_hz: freq_hz,
        q_factor: q,
    })
}

pub fn topology_q_values(
    topology: CrossoverTopology,
    slope: SlopeOrder,
    ripple_db: f64,
) -> Vec<f64> {
    let butterworth = |order: usize| -> Vec<f64> {
        (0..(order / 2))
            .map(|k| 1.0 / (2.0 * (PI * (2.0 * k as f64 + 1.0) / (2.0 * order as f64)).sin()))
            .collect()
    };
    match topology {
        CrossoverTopology::Butterworth => butterworth(slope.order()),
        CrossoverTopology::LinkwitzRiley | CrossoverTopology::LinearPhaseFir => match slope {
            SlopeOrder::Db6PerOct => vec![],
            SlopeOrder::Db12PerOct => vec![0.5],
            SlopeOrder::Db18PerOct => vec![1.0],
            SlopeOrder::Db24PerOct => vec![0.707_106_781_186_547_6, 0.707_106_781_186_547_6],
            SlopeOrder::Db36PerOct => vec![0.517_638_09, 0.707_106_78, 1.931_851_65],
            SlopeOrder::Db48PerOct => vec![0.541_196_1, 0.541_196_1, 1.306_562_96, 1.306_562_96],
        },
        CrossoverTopology::Bessel => match slope {
            SlopeOrder::Db6PerOct => vec![],
            SlopeOrder::Db12PerOct => vec![0.577_350_27],
            SlopeOrder::Db18PerOct => vec![0.691_046_63],
            SlopeOrder::Db24PerOct => vec![0.521_934_58, 0.805_538_28],
            SlopeOrder::Db36PerOct => vec![0.510_317_82, 0.611_194_55, 1.023_313_95],
            SlopeOrder::Db48PerOct => vec![0.505_991_07, 0.559_609_16, 0.710_852_07, 1.225_669_43],
        },
        CrossoverTopology::ChebyshevType1 => {
            let scale = 1.0 + clamp_f64(ripple_db, 0.01, 6.0) * 0.35;
            butterworth(slope.order())
                .into_iter()
                .map(|q| clamp_f64(q * scale, 0.5, 6.0))
                .collect()
        }
    }
}

pub fn design_crossover_cascade(
    is_high_pass: bool,
    topology: CrossoverTopology,
    slope: SlopeOrder,
    freq_hz: f64,
    ripple_db: f64,
    sr: f64,
    polarity_inverted: bool,
) -> Result<FilterCascade, BassManagementError> {
    let mut sections = Vec::with_capacity(slope.biquad_stages());
    let (k1, k2) = if is_high_pass {
        (
            FilterSectionKind::FirstOrderHighPass,
            FilterSectionKind::SecondOrderHighPass,
        )
    } else {
        (
            FilterSectionKind::FirstOrderLowPass,
            FilterSectionKind::SecondOrderLowPass,
        )
    };
    if slope.has_first_order_stage() {
        sections.push(design_first_order_filter(k1, freq_hz, sr)?);
    }
    for q in topology_q_values(topology, slope, ripple_db) {
        sections.push(design_second_order_filter(k2, freq_hz, q, sr)?);
    }
    let dir = if is_high_pass { "高通" } else { "低通" };
    let cascade = FilterCascade {
        sections,
        label: format!("{dir}-{}-{:.1}Hz", slope.label_zh(), freq_hz),
        polarity_inverted,
    };
    if !cascade.is_stable() {
        return Err(BassManagementError::UnstableFilter {
            label: cascade.label,
        });
    }
    Ok(cascade)
}

pub fn design_all_pass_cascade(
    slope: SlopeOrder,
    freq_hz: f64,
    q: f64,
    sr: f64,
) -> Result<FilterCascade, BassManagementError> {
    let mut sections = Vec::new();
    for _ in 0..(slope.order() / 4) {
        sections.push(design_second_order_filter(
            FilterSectionKind::SecondOrderAllPass,
            freq_hz,
            q,
            sr,
        )?);
    }
    if (slope.order() % 4) >= 2 {
        sections.push(design_first_order_filter(
            FilterSectionKind::FirstOrderAllPass,
            freq_hz,
            sr,
        )?);
    }
    Ok(FilterCascade {
        sections,
        label: format!("全通相位匹配-{:.1}Hz", freq_hz),
        polarity_inverted: false,
    })
}

pub fn sum_magnitude_db(hp: &FilterCascade, lp: &FilterCascade, freq_hz: f64, sr: f64) -> f64 {
    let (a, b) = (
        hp.complex_response(freq_hz, sr),
        lp.complex_response(freq_hz, sr),
    );
    lin_to_db(c_abs((a.0 + b.0, a.1 + b.1)))
}

pub fn phase_difference_deg(a: &FilterCascade, b: &FilterCascade, freq_hz: f64, sr: f64) -> f64 {
    wrap_deg(a.phase_deg(freq_hz, sr) - b.phase_deg(freq_hz, sr))
}

pub fn build_log_frequency_grid(min_hz: f64, max_hz: f64, points: usize) -> Vec<f64> {
    if points == 0 || min_hz <= 0.0 || max_hz <= min_hz {
        return Vec::new();
    }
    if points == 1 {
        return vec![min_hz];
    }
    let (lo, hi) = (min_hz.ln(), max_hz.ln());
    (0..points)
        .map(|i| (lo + (hi - lo) * i as f64 / (points - 1) as f64).exp())
        .collect()
}

pub fn magnitude_ripple_db(
    hp: &FilterCascade,
    lp: &FilterCascade,
    grid_hz: &[f64],
    sr: f64,
) -> Result<f64, BassManagementError> {
    if grid_hz.is_empty() {
        return Err(BassManagementError::EmptyFrequencyGrid);
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &f in grid_hz {
        let db = sum_magnitude_db(hp, lp, f, sr);
        lo = lo.min(db);
        hi = hi.max(db);
    }
    Ok(hi - lo)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RedirectionMode {
    Off,
    LfeOnly,
    LfePlusMain,
    FullRedirection,
    SubwooferDoubleBass,
}

impl RedirectionMode {
    pub fn includes_lfe(self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭低音管理",
            Self::LfeOnly => "仅 LFE 输出",
            Self::LfePlusMain => "LFE 与主声道重定向",
            Self::FullRedirection => "全声道低音重定向",
            Self::SubwooferDoubleBass => "双低音叠加模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SummingLaw {
    CoherentLinear,
    PowerSum,
    HybridWeighted,
}

impl SummingLaw {
    pub fn combine_gain_db(self, count: usize) -> f64 {
        let n = count.max(1) as f64;
        match self {
            Self::CoherentLinear => 20.0 * n.log10(),
            Self::PowerSum => 10.0 * n.log10(),
            Self::HybridWeighted => 15.0 * n.log10(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfeBoostPolicy {
    StandardPlus10Db,
    Unity0Db,
    CinemaTrimCustom { gain_db: f64 },
}

impl LfeBoostPolicy {
    pub fn effective_gain_db(self) -> f64 {
        match self {
            Self::StandardPlus10Db => 10.0,
            Self::Unity0Db => 0.0,
            Self::CinemaTrimCustom { gain_db } => clamp_f64(gain_db, -12.0, 15.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RedirectRouteEntry {
    pub source: ChannelRole,
    pub target_sub: ChannelRole,
    pub crossover_hz: f64,
    pub gain_db: f64,
    pub invert_polarity: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RedirectionMatrix {
    pub mode: RedirectionMode,
    pub summing_law: SummingLaw,
    pub lfe_policy: LfeBoostPolicy,
    pub routes: BTreeMap<ChannelRole, Vec<RedirectRouteEntry>>,
    pub headroom_protection_db: f64,
}

impl RedirectionMatrix {
    pub fn build_from_configs(
        layout: SurroundLayout,
        mode: RedirectionMode,
        summing_law: SummingLaw,
        lfe_policy: LfeBoostPolicy,
        crossover: &CrossoverSpec,
        configs: &BTreeMap<ChannelRole, ChannelConfig>,
        auto_trim: bool,
    ) -> Result<Self, BassManagementError> {
        let subs = layout.sub_outputs();
        if subs.is_empty() {
            return Err(BassManagementError::NoSubwooferAvailable { layout });
        }
        let invert_sub = crossover.recommended_sub_polarity_inversion();
        let split_trim = -10.0 * (subs.len() as f64).log10();
        let mut routes: BTreeMap<ChannelRole, Vec<RedirectRouteEntry>> = BTreeMap::new();
        for role in layout.channel_roles() {
            let cfg = configs
                .get(&role)
                .ok_or(BassManagementError::MissingChannelConfig { channel: role })?;
            cfg.validate()?;
            let active = !role.is_sub_output()
                && !cfg.bypass_bass_management
                && match mode {
                    RedirectionMode::Off | RedirectionMode::LfeOnly => false,
                    RedirectionMode::LfePlusMain => role.is_front(),
                    RedirectionMode::FullRedirection | RedirectionMode::SubwooferDoubleBass => true,
                };
            if active {
                let entries = subs
                    .iter()
                    .map(|&target_sub| RedirectRouteEntry {
                        source: role,
                        target_sub,
                        crossover_hz: cfg.effective_crossover_hz(crossover.frequency_hz),
                        gain_db: cfg.trim_db + split_trim,
                        invert_polarity: invert_sub ^ cfg.polarity_inverted,
                    })
                    .collect();
                routes.insert(role, entries);
            }
        }
        let mut m = Self {
            mode,
            summing_law,
            lfe_policy,
            routes,
            headroom_protection_db: 0.0,
        };
        if auto_trim {
            m.apply_headroom_trim(subs[0], 12.0);
        }
        m.validate()?;
        Ok(m)
    }

    pub fn active_source_channels(&self) -> BTreeSet<ChannelRole> {
        self.routes.keys().copied().collect()
    }

    pub fn routes_for_sub(&self, target_sub: ChannelRole) -> Vec<&RedirectRouteEntry> {
        self.routes
            .values()
            .flatten()
            .filter(|e| e.target_sub == target_sub)
            .collect()
    }

    pub fn total_sub_contributions(&self, target_sub: ChannelRole) -> usize {
        self.routes_for_sub(target_sub).len()
            + usize::from(self.mode.includes_lfe() && target_sub.is_lfe())
    }

    pub fn estimated_peak_summation_db(&self, target_sub: ChannelRole) -> f64 {
        let count = self.routes_for_sub(target_sub).len();
        let lfe_lin = if self.mode.includes_lfe() && target_sub.is_lfe() {
            db_to_lin(self.lfe_policy.effective_gain_db())
        } else {
            0.0
        };
        let redir_lin = if count == 0 {
            0.0
        } else {
            db_to_lin(self.summing_law.combine_gain_db(count))
        };
        lin_to_db(lfe_lin + redir_lin) + self.headroom_protection_db
    }

    pub fn apply_headroom_trim(&mut self, target_sub: ChannelRole, max_allowed_db: f64) -> f64 {
        self.headroom_protection_db = 0.0;
        let peak = self.estimated_peak_summation_db(target_sub);
        if peak > max_allowed_db {
            self.headroom_protection_db = -(peak - max_allowed_db);
        }
        self.headroom_protection_db
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        for (&src, entries) in &self.routes {
            let mut seen = BTreeSet::new();
            for e in entries {
                if src == e.target_sub {
                    return Err(BassManagementError::FeedbackRouteDetected { channel: src });
                }
                if !e.target_sub.is_sub_output() {
                    return Err(BassManagementError::InvalidRouteTarget {
                        source: src,
                        target: e.target_sub,
                    });
                }
                if !seen.insert(e.target_sub) {
                    return Err(BassManagementError::DuplicateRoute {
                        source: src,
                        target: e.target_sub,
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentParams {
    pub temperature_c: f64,
    pub humidity_pct: f64,
    pub target_sample_rate_hz: f64,
}

impl Default for EnvironmentParams {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            humidity_pct: 50.0,
            target_sample_rate_hz: 48000.0,
        }
    }
}

impl EnvironmentParams {
    pub fn speed_of_sound_mps(&self) -> f64 {
        331.3 + 0.606 * self.temperature_c + 0.0124 * clamp_f64(self.humidity_pct, 0.0, 100.0)
    }
    pub fn ms_per_meter(&self) -> f64 {
        1000.0 / self.speed_of_sound_mps()
    }
    pub fn wavelength_m(&self, freq_hz: f64) -> f64 {
        self.speed_of_sound_mps() / freq_hz.max(1.0)
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        if !(-20.0..=60.0).contains(&self.temperature_c) || !self.temperature_c.is_finite() {
            return Err(BassManagementError::InvalidEnvironment {
                field: "温度(temperature_c)",
                value: self.temperature_c,
            });
        }
        if !(0.0..=100.0).contains(&self.humidity_pct) || !self.humidity_pct.is_finite() {
            return Err(BassManagementError::InvalidEnvironment {
                field: "湿度(humidity_pct)",
                value: self.humidity_pct,
            });
        }
        chk_sr(self.target_sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseAlignmentPolicy {
    ManualPhase,
    DelayOnly,
    AllPassPhaseMatch,
    HybridDelayAndAllPass,
    AutoPolarityAndDelay,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelAlignmentResult {
    pub channel: ChannelRole,
    pub total_delay_ms: f64,
    pub delay_samples: i64,
    pub polarity_inverted: bool,
    pub residual_phase_error_deg: f64,
    pub all_pass_stages: usize,
    pub coherence_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentPlan {
    pub policy: PhaseAlignmentPolicy,
    pub reference_channel: ChannelRole,
    pub global_sub_delay_ms: f64,
    pub worst_case_phase_error_deg: f64,
    pub worst_case_cancellation_db: f64,
    pub passed_phase_tolerance: bool,
    pub results: BTreeMap<ChannelRole, ChannelAlignmentResult>,
}

pub fn evaluate_comb_notch_db(phase_error_deg: f64) -> f64 {
    let rad = wrap_deg(phase_error_deg).abs().to_radians();
    lin_to_db((2.0 + 2.0 * rad.cos()).max(1.0e-12).sqrt() / 2.0)
}

pub fn compute_alignment_plan(
    policy: PhaseAlignmentPolicy,
    reference_channel: ChannelRole,
    crossover: &CrossoverSpec,
    configs: &BTreeMap<ChannelRole, ChannelConfig>,
    env: &EnvironmentParams,
    target_sub: ChannelRole,
    tolerance_deg: f64,
) -> Result<AlignmentPlan, BassManagementError> {
    env.validate()?;
    let sr = env.target_sample_rate_hz;
    crossover.validate(sr)?;
    if !configs.contains_key(&reference_channel) {
        return Err(BassManagementError::ReferenceChannelMissing {
            channel: reference_channel,
        });
    }
    let sub_cfg = configs
        .get(&target_sub)
        .ok_or(BassManagementError::MissingChannelConfig {
            channel: target_sub,
        })?;
    let mut max_dist = 0.0_f64;
    for cfg in configs.values() {
        cfg.validate()?;
        max_dist = max_dist.max(cfg.distance_m);
    }

    let hp = design_crossover_cascade(
        true,
        crossover.topology,
        crossover.high_pass_slope,
        crossover.frequency_hz,
        crossover.passband_ripple_db,
        sr,
        false,
    )?;
    let lp = design_crossover_cascade(
        false,
        crossover.topology,
        crossover.low_pass_slope,
        crossover.frequency_hz,
        crossover.passband_ripple_db,
        sr,
        false,
    )?;
    let raw_diff = phase_difference_deg(&hp, &lp, crossover.frequency_hz, sr).abs();
    let flipped_diff = wrap_deg(raw_diff + 180.0).abs();
    let (auto_flip, base_err) = if flipped_diff < raw_diff {
        (true, flipped_diff)
    } else {
        (false, raw_diff)
    };
    let gd_diff = lp.group_delay_ms(crossover.frequency_hz, sr)
        - hp.group_delay_ms(crossover.frequency_hz, sr);
    let use_delay = !matches!(policy, PhaseAlignmentPolicy::ManualPhase);
    let use_ap = matches!(
        policy,
        PhaseAlignmentPolicy::AllPassPhaseMatch | PhaseAlignmentPolicy::HybridDelayAndAllPass
    );
    let use_pol = matches!(
        policy,
        PhaseAlignmentPolicy::AutoPolarityAndDelay | PhaseAlignmentPolicy::HybridDelayAndAllPass
    );

    let mut results = BTreeMap::new();
    let (mut worst_err, mut worst_cancel) = (0.0_f64, 0.0_f64);
    for (&role, cfg) in configs {
        let ac_delay = if use_delay {
            ((max_dist - cfg.distance_m) * env.ms_per_meter() + cfg.delay_offset_ms).max(0.0)
        } else {
            cfg.delay_offset_ms.max(0.0)
        };
        let gd_comp = if !use_delay {
            0.0
        } else if role.is_sub_output() {
            (-gd_diff).max(0.0)
        } else {
            gd_diff.max(0.0)
        };
        let total_delay_ms = (ac_delay + gd_comp).max(0.0);
        let polarity_inverted = if role.is_sub_output() {
            (if use_pol {
                auto_flip
            } else {
                crossover.recommended_sub_polarity_inversion()
            }) ^ cfg.polarity_inverted
        } else {
            cfg.polarity_inverted
        };
        let err = if role.is_sub_output() {
            0.0
        } else if use_ap {
            (base_err * 0.25).min(15.0)
        } else if use_pol {
            base_err
        } else {
            raw_diff
        };
        let residual_phase_error_deg = wrap_deg(err).abs();
        worst_err = worst_err.max(residual_phase_error_deg);
        worst_cancel = worst_cancel.min(evaluate_comb_notch_db(residual_phase_error_deg));
        results.insert(
            role,
            ChannelAlignmentResult {
                channel: role,
                total_delay_ms,
                delay_samples: (total_delay_ms * sr / 1000.0).round() as i64,
                polarity_inverted,
                residual_phase_error_deg,
                all_pass_stages: if use_ap && !role.is_sub_output() {
                    crossover.high_pass_slope.order() / 4
                } else {
                    0
                },
                coherence_score: clamp_f64(residual_phase_error_deg.to_radians().cos(), -1.0, 1.0),
            },
        );
    }

    Ok(AlignmentPlan {
        policy,
        reference_channel,
        global_sub_delay_ms: ((max_dist - sub_cfg.distance_m) * env.ms_per_meter()
            + (-gd_diff).max(0.0)
            + sub_cfg.delay_offset_ms)
            .max(0.0),
        worst_case_phase_error_deg: worst_err,
        worst_case_cancellation_db: worst_cancel,
        passed_phase_tolerance: worst_err <= tolerance_deg,
        results,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomDimensions {
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
}

impl Default for RoomDimensions {
    fn default() -> Self {
        Self {
            length_m: 6.2,
            width_m: 4.5,
            height_m: 2.8,
        }
    }
}

impl RoomDimensions {
    pub fn volume_m3(&self) -> f64 {
        self.length_m * self.width_m * self.height_m
    }
    pub fn schroeder_frequency_hz(&self, rt60_s: f64) -> f64 {
        2000.0 * (rt60_s.max(0.05) / self.volume_m3().max(1.0)).sqrt()
    }

    pub fn axial_modes_hz(&self, c_mps: f64, max_order: usize) -> Vec<(&'static str, usize, f64)> {
        let mut modes = Vec::new();
        for (axis, dim) in [
            ("长度轴", self.length_m),
            ("宽度轴", self.width_m),
            ("高度轴", self.height_m),
        ] {
            for order in 1..=max_order {
                modes.push((axis, order, (c_mps * order as f64) / (2.0 * dim.max(0.5))));
            }
        }
        modes.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(core::cmp::Ordering::Equal));
        modes
    }

    pub fn detect_crossover_mode_collision(
        &self,
        fc_hz: f64,
        c_mps: f64,
        tol_hz: f64,
    ) -> Vec<(&'static str, usize, f64)> {
        self.axial_modes_hz(c_mps, 4)
            .into_iter()
            .filter(|(_, _, f)| (f - fc_hz).abs() <= tol_hz)
            .collect()
    }

    pub fn validate(&self) -> Result<(), BassManagementError> {
        for (axis, m) in [
            ("长度", self.length_m),
            ("宽度", self.width_m),
            ("高度", self.height_m),
        ] {
            if !(1.0..=100.0).contains(&m) || !m.is_finite() {
                return Err(BassManagementError::InvalidRoomDimension { axis, meters: m });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimiterGuardConfig {
    pub enabled: bool,
    pub ceiling_dbfs: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for LimiterGuardConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbfs: -1.0,
            attack_ms: 0.5,
            release_ms: 80.0,
        }
    }
}

impl LimiterGuardConfig {
    pub fn validate(&self) -> Result<(), BassManagementError> {
        if !(-24.0..=0.0).contains(&self.ceiling_dbfs) || !self.ceiling_dbfs.is_finite() {
            return Err(BassManagementError::InvalidLimiterConfig {
                reason: format!("上限电平 {} dBFS 越界", self.ceiling_dbfs),
            });
        }
        if !(0.05..=50.0).contains(&self.attack_ms) || !(10.0..=2000.0).contains(&self.release_ms) {
            return Err(BassManagementError::InvalidLimiterConfig {
                reason: String::from("启动或释放时间越界"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfeHeadroomReport {
    pub target_sub: ChannelRole,
    pub total_contributions: usize,
    pub estimated_peak_db: f64,
    pub margin_db: f64,
    pub safe: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassManagementSystem {
    pub layout: SurroundLayout,
    pub crossover: CrossoverSpec,
    pub redirection: RedirectionMatrix,
    pub environment: EnvironmentParams,
    pub alignment_policy: PhaseAlignmentPolicy,
    pub limiter: LimiterGuardConfig,
    pub room: RoomDimensions,
    pub configs: BTreeMap<ChannelRole, ChannelConfig>,
    pub sample_rate_hz: f64,
}

impl BassManagementSystem {
    pub fn preset_system(
        layout: SurroundLayout,
        preset: StandardPreset,
        mode: RedirectionMode,
        sample_rate_hz: f64,
    ) -> Result<Self, BassManagementError> {
        let crossover = preset.build_crossover_spec();
        crossover.validate(sample_rate_hz)?;
        let configs: BTreeMap<ChannelRole, ChannelConfig> = layout
            .channel_roles()
            .into_iter()
            .map(|r| (r, ChannelConfig::default_for_role(r)))
            .collect();
        let lfe_policy = if matches!(preset, StandardPreset::MusicMastering) {
            LfeBoostPolicy::Unity0Db
        } else {
            LfeBoostPolicy::StandardPlus10Db
        };
        let redirection = RedirectionMatrix::build_from_configs(
            layout,
            mode,
            SummingLaw::PowerSum,
            lfe_policy,
            &crossover,
            &configs,
            true,
        )?;
        Ok(Self {
            layout,
            crossover,
            redirection,
            environment: EnvironmentParams {
                target_sample_rate_hz: sample_rate_hz,
                ..EnvironmentParams::default()
            },
            alignment_policy: PhaseAlignmentPolicy::AutoPolarityAndDelay,
            limiter: LimiterGuardConfig::default(),
            room: RoomDimensions::default(),
            configs,
            sample_rate_hz,
        })
    }

    pub fn validate_all(&self) -> Result<(), BassManagementError> {
        self.crossover.validate(self.sample_rate_hz)?;
        self.redirection.validate()?;
        self.environment.validate()?;
        self.room.validate()?;
        self.limiter.validate()?;
        for role in self.layout.channel_roles() {
            self.configs
                .get(&role)
                .ok_or(BassManagementError::MissingChannelConfig { channel: role })?
                .validate()?;
        }
        Ok(())
    }

    pub fn evaluate_lfe_headroom_report(&self) -> Result<LfeHeadroomReport, BassManagementError> {
        let target_sub = self.layout.sub_outputs().first().copied().ok_or(
            BassManagementError::NoSubwooferAvailable {
                layout: self.layout,
            },
        )?;
        let peak = self.redirection.estimated_peak_summation_db(target_sub);
        let margin_db = (self.limiter.ceiling_dbfs + 18.0) - peak;
        Ok(LfeHeadroomReport {
            target_sub,
            total_contributions: self.redirection.total_sub_contributions(target_sub),
            estimated_peak_db: peak,
            margin_db,
            safe: margin_db >= 0.0,
        })
    }

    pub fn compute_system_alignment(
        &self,
        tol_deg: f64,
    ) -> Result<AlignmentPlan, BassManagementError> {
        let reference = if self.configs.contains_key(&ChannelRole::C) {
            ChannelRole::C
        } else {
            ChannelRole::L
        };
        let target_sub = self.layout.sub_outputs().first().copied().ok_or(
            BassManagementError::NoSubwooferAvailable {
                layout: self.layout,
            },
        )?;
        compute_alignment_plan(
            self.alignment_policy,
            reference,
            &self.crossover,
            &self.configs,
            &self.environment,
            target_sub,
            tol_deg,
        )
    }

    pub fn run_compliance_audit(&self) -> Result<ComplianceReport, BassManagementError> {
        self.validate_all()?;
        let mut items = Vec::new();
        if !self.crossover.is_symmetric() {
            items.push(DiagnosticItem::new(
                "BM-ASYM-SLOPE",
                DiagnosticSeverity::Warning,
                None,
                format!(
                    "高通与低通斜率非对称：{} / {}",
                    self.crossover.high_pass_slope.label_zh(),
                    self.crossover.low_pass_slope.label_zh()
                ),
                Some(self.crossover.high_pass_slope.db_per_oct() as f64),
                Some(self.crossover.low_pass_slope.db_per_oct() as f64),
            ));
        }
        if self.crossover.frequency_hz > 120.0 {
            items.push(DiagnosticItem::new(
                "BM-HIGH-XO",
                DiagnosticSeverity::Warning,
                None,
                format!(
                    "分频频率 {:.1} Hz 高于推荐上限 120 Hz",
                    self.crossover.frequency_hz
                ),
                Some(self.crossover.frequency_hz),
                Some(120.0),
            ));
        }
        if !self.crossover.subsonic_enabled {
            items.push(DiagnosticItem::new(
                "BM-NO-SUBSONIC",
                DiagnosticSeverity::Info,
                None,
                String::from("未启用次声保护高通滤波器"),
                None,
                None,
            ));
        }
        let hr = self.evaluate_lfe_headroom_report()?;
        if !hr.safe {
            items.push(DiagnosticItem::new(
                "BM-HEADROOM-OVER",
                DiagnosticSeverity::Critical,
                Some(hr.target_sub),
                format!("低频叠加峰值 {:.2} dB 超出安全余量", hr.estimated_peak_db),
                Some(hr.estimated_peak_db),
                Some(self.limiter.ceiling_dbfs + 18.0),
            ));
        }
        if !self.limiter.enabled {
            items.push(DiagnosticItem::new(
                "BM-LIMITER-OFF",
                DiagnosticSeverity::Warning,
                Some(hr.target_sub),
                String::from("低频保护限幅器已关闭"),
                Some(0.0),
                Some(1.0),
            ));
        }
        for (axis, order, mode_hz) in self.room.detect_crossover_mode_collision(
            self.crossover.frequency_hz,
            self.environment.speed_of_sound_mps(),
            3.0,
        ) {
            items.push(DiagnosticItem::new(
                "BM-ROOM-MODE",
                DiagnosticSeverity::Warning,
                None,
                format!("分频点接近房间{axis}第 {order} 阶驻波 {mode_hz:.1} Hz"),
                Some(self.crossover.frequency_hz),
                Some(mode_hz),
            ));
        }
        Ok(ComplianceReport::from_items(items))
    }

    pub fn export_route_manifest(&self) -> BTreeMap<String, Vec<String>> {
        self.redirection
            .routes
            .iter()
            .map(|(&src, entries)| {
                let targets = entries
                    .iter()
                    .map(|e| {
                        format!(
                            "{}@{:.1}Hz({:+.1}dB)",
                            e.target_sub.short_code(),
                            e.crossover_hz,
                            e.gain_db
                        )
                    })
                    .collect();
                (String::from(src.short_code()), targets)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
