use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const SPEC_SCHEMA_VERSION: u32 = 1;
pub const MAX_BED_CHANNELS: usize = 16;
pub const STEREO_CHANNEL_COUNT: usize = 2;
pub const UNITY_GAIN: f64 = 1.0;
pub const INV_SQRT2: f64 = std::f64::consts::FRAC_1_SQRT_2;
pub const MINUS_4_5_DB: f64 = 0.5956621435290105;
pub const MINUS_6_DB: f64 = 0.5011872336272722;
pub const LFE_STANDARD_MUTE: f64 = 0.0;
pub const LFE_MINUS_10_DB: f64 = 0.31622776601683794;
pub const DEFAULT_PHASE_TOLERANCE_DEG: f64 = 15.0;
pub const MIN_MONO_CORRELATION_THRESHOLD: f64 = 0.0;
pub const MAX_TRUE_PEAK_HEADROOM_LINEAR: f64 = 1.0;
pub const DENORMAL_THRESHOLD: f64 = 1e-20;
pub const MAX_MATRIX_COEFFICIENT_ABS: f64 = 2.0;

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

const STEREO_20_CHANNELS: [BedChannelId; 2] = [BedChannelId::L, BedChannelId::R];

const SURROUND_51_CHANNELS: [BedChannelId; 6] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Lss,
    BedChannelId::Rss,
];

const ATMOS_712_CHANNELS: [BedChannelId; 10] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Lss,
    BedChannelId::Rss,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltm,
    BedChannelId::Rtm,
];

const ATMOS_714_CHANNELS: [BedChannelId; 12] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Lss,
    BedChannelId::Rss,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];

const ATMOS_914_CHANNELS: [BedChannelId; 14] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Lw,
    BedChannelId::Rw,
    BedChannelId::Lss,
    BedChannelId::Rss,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];

const ATMOS_916_CHANNELS: [BedChannelId; 16] = [
    BedChannelId::L,
    BedChannelId::R,
    BedChannelId::C,
    BedChannelId::Lfe,
    BedChannelId::Lw,
    BedChannelId::Rw,
    BedChannelId::Lss,
    BedChannelId::Rss,
    BedChannelId::Lrs,
    BedChannelId::Rrs,
    BedChannelId::Ltf,
    BedChannelId::Rtf,
    BedChannelId::Ltm,
    BedChannelId::Rtm,
    BedChannelId::Ltr,
    BedChannelId::Rtr,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl BedLayoutKind {
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    pub const fn channels(self) -> &'static [BedChannelId] {
        match self {
            Self::Stereo20 => &STEREO_20_CHANNELS,
            Self::Surround51 => &SURROUND_51_CHANNELS,
            Self::Atmos712 => &ATMOS_712_CHANNELS,
            Self::Atmos714 => &ATMOS_714_CHANNELS,
            Self::Atmos914 => &ATMOS_914_CHANNELS,
            Self::Atmos916 => &ATMOS_916_CHANNELS,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub const fn has_height_layer(self) -> bool {
        matches!(
            self,
            Self::Atmos712 | Self::Atmos714 | Self::Atmos914 | Self::Atmos916
        )
    }

    pub const fn has_wide_layer(self) -> bool {
        matches!(self, Self::Atmos914 | Self::Atmos916)
    }

    pub const fn lfe_channel_index(self) -> Option<usize> {
        match self {
            Self::Stereo20 => None,
            Self::Surround51
            | Self::Atmos712
            | Self::Atmos714
            | Self::Atmos914
            | Self::Atmos916 => Some(3),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BedChannelId {
    L,
    R,
    C,
    Lfe,
    Lw,
    Rw,
    Lss,
    Rss,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

impl BedChannelId {
    pub const fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Lss => "Lss",
            Self::Rss => "Rss",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::L => "左前",
            Self::R => "右前",
            Self::C => "中置",
            Self::Lfe => "低频效果",
            Self::Lw => "左宽",
            Self::Rw => "右宽",
            Self::Lss => "左侧环绕",
            Self::Rss => "右侧环绕",
            Self::Lrs => "左后环绕",
            Self::Rrs => "右后环绕",
            Self::Ltf => "左顶前",
            Self::Rtf => "右顶前",
            Self::Ltm => "左顶中",
            Self::Rtm => "右顶中",
            Self::Ltr => "左顶后",
            Self::Rtr => "右顶后",
        }
    }

    pub const fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub const fn is_center(self) -> bool {
        matches!(self, Self::C)
    }

    pub const fn is_height(self) -> bool {
        matches!(
            self,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr
        )
    }

    pub const fn mirror_pair(self) -> Option<Self> {
        match self {
            Self::L => Some(Self::R),
            Self::R => Some(Self::L),
            Self::Lw => Some(Self::Rw),
            Self::Rw => Some(Self::Lw),
            Self::Lss => Some(Self::Rss),
            Self::Rss => Some(Self::Lss),
            Self::Lrs => Some(Self::Rrs),
            Self::Rrs => Some(Self::Lrs),
            Self::Ltf => Some(Self::Rtf),
            Self::Rtf => Some(Self::Ltf),
            Self::Ltm => Some(Self::Rtm),
            Self::Rtm => Some(Self::Ltm),
            Self::Ltr => Some(Self::Rtr),
            Self::Rtr => Some(Self::Ltr),
            Self::C | Self::Lfe => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownmixStandard {
    ItuBs775LoRo,
    DolbyAtmosLoRo,
    DolbyProLogicLtRt,
    BroadcastEbuR128,
    MonoSafeCheck,
}

impl DownmixStandard {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ItuBs775LoRo => "ITU-R BS.775 Lo/Ro 标准折混",
            Self::DolbyAtmosLoRo => "Dolby Atmos 商业 Lo/Ro 折混",
            Self::DolbyProLogicLtRt => "Lt/Rt 相移兼容折混",
            Self::BroadcastEbuR128 => "广播 EBU R128 保守折混",
            Self::MonoSafeCheck => "单声道兼容性校核折混",
        }
    }

    pub const fn is_phase_shifted(self) -> bool {
        matches!(self, Self::DolbyProLogicLtRt)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfeFoldMode {
    Mute,
    AttenuatedMinus10Db,
    Custom { gain_linear: f64 },
}

impl LfeFoldMode {
    pub fn resolve_gain(self) -> Result<f64, DownmixSpecError> {
        match self {
            Self::Mute => Ok(LFE_STANDARD_MUTE),
            Self::AttenuatedMinus10Db => Ok(LFE_MINUS_10_DB),
            Self::Custom { gain_linear } => {
                if !gain_linear.is_finite()
                    || !(0.0..=MAX_TRUE_PEAK_HEADROOM_LINEAR).contains(&gain_linear)
                {
                    return Err(DownmixSpecError::LfeSafetyViolation { gain_linear });
                }
                Ok(normalize_zero(gain_linear))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationMode {
    None,
    PeakSafe,
    EnergyPreserving,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhasePolarity {
    InPhase,
    Inverted,
    QuadraturePos90,
    QuadratureNeg90,
}

impl PhasePolarity {
    pub const fn degrees(self) -> f64 {
        match self {
            Self::InPhase => 0.0,
            Self::Inverted => 180.0,
            Self::QuadraturePos90 => 90.0,
            Self::QuadratureNeg90 => -90.0,
        }
    }

    pub const fn real_sign(self) -> f64 {
        match self {
            Self::InPhase => 1.0,
            Self::Inverted => -1.0,
            Self::QuadraturePos90 | Self::QuadratureNeg90 => 0.0,
        }
    }

    pub const fn is_quadrature(self) -> bool {
        matches!(self, Self::QuadraturePos90 | Self::QuadratureNeg90)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::InPhase => "同相 (0°)",
            Self::Inverted => "反相 (180°)",
            Self::QuadraturePos90 => "正交 (+90°)",
            Self::QuadratureNeg90 => "正交 (-90°)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseCheckStatus {
    Pass,
    Warning,
    Fail,
}

impl PhaseCheckStatus {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warning => "警告",
            Self::Fail => "不通过",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DownmixSpecError {
    NonFiniteCoefficient {
        channel: &'static str,
        field: &'static str,
    },
    CoefficientOutOfRange {
        channel: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    ChannelCountMismatch {
        layout: BedLayoutKind,
        expected: usize,
        actual: usize,
    },
    MissingChannelEntry {
        layout: BedLayoutKind,
        channel: BedChannelId,
    },
    UnexpectedChannelForLayout {
        layout: BedLayoutKind,
        channel: BedChannelId,
    },
    ZeroEnergyMatrix,
    InvalidTolerance {
        value: f64,
    },
    NonFiniteAudioSample {
        frame_index: usize,
        channel_index: usize,
    },
    MismatchedStereoBufferLength {
        left_len: usize,
        right_len: usize,
    },
    EmptyAudioSignal,
    OutputBufferTooSmall {
        required: usize,
        provided: usize,
    },
    LfeSafetyViolation {
        gain_linear: f64,
    },
}

impl fmt::Display for DownmixSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteCoefficient { channel, field } => {
                write!(
                    f,
                    "声道 {channel} 的系数 {field} 包含非有限数值（NaN 或无穷大）"
                )
            }
            Self::CoefficientOutOfRange {
                channel,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "声道 {channel} 的折混系数 {value:.6} 超出允许范围 [{min:.3}, {max:.3}]"
                )
            }
            Self::ChannelCountMismatch {
                layout,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "布局 {} 期望 {expected} 个声道，实际输入 {actual} 个声道",
                    layout.label_zh()
                )
            }
            Self::MissingChannelEntry { layout, channel } => {
                write!(
                    f,
                    "布局 {} 的折混矩阵缺少必需声道 {}",
                    layout.label_zh(),
                    channel.label_zh()
                )
            }
            Self::UnexpectedChannelForLayout { layout, channel } => {
                write!(
                    f,
                    "布局 {} 的折混矩阵包含非所属声道 {}",
                    layout.label_zh(),
                    channel.label_zh()
                )
            }
            Self::ZeroEnergyMatrix => {
                write!(f, "折混矩阵总能量为零，无法执行归一化或有效折混")
            }
            Self::InvalidTolerance { value } => {
                write!(
                    f,
                    "相位或对称校验容差非法（需为非负有限数值），实际值: {value}"
                )
            }
            Self::NonFiniteAudioSample {
                frame_index,
                channel_index,
            } => {
                write!(
                    f,
                    "音频帧 {frame_index} 声道索引 {channel_index} 包含非法采样值（NaN 或无穷大）"
                )
            }
            Self::MismatchedStereoBufferLength {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "立体声审计缓冲长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
            Self::EmptyAudioSignal => {
                write!(f, "待审计的立体声音频缓冲为空，无法计算相位相关性")
            }
            Self::OutputBufferTooSmall { required, provided } => {
                write!(f, "输出缓冲长度不足：需要 {required}，实际提供 {provided}")
            }
            Self::LfeSafetyViolation { gain_linear } => {
                write!(
                    f,
                    "低频效果声道折混增益 {gain_linear} 超出安全范围 [0.0, 1.0]"
                )
            }
        }
    }
}

impl Error for DownmixSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelFoldCoeff {
    pub channel: BedChannelId,
    pub left_gain: f64,
    pub right_gain: f64,
    pub left_phase: PhasePolarity,
    pub right_phase: PhasePolarity,
}

impl ChannelFoldCoeff {
    pub const fn new(
        channel: BedChannelId,
        left_gain: f64,
        right_gain: f64,
        left_phase: PhasePolarity,
        right_phase: PhasePolarity,
    ) -> Self {
        Self {
            channel,
            left_gain,
            right_gain,
            left_phase,
            right_phase,
        }
    }

    pub fn validate(&self) -> Result<(), DownmixSpecError> {
        validate_coeff(self.channel.code(), "left_gain", self.left_gain)?;
        validate_coeff(self.channel.code(), "right_gain", self.right_gain)?;
        Ok(())
    }

    pub fn effective_left(self) -> f64 {
        let signed = if self.left_phase.is_quadrature() {
            0.0
        } else {
            self.left_gain * self.left_phase.real_sign()
        };
        normalize_zero(flush_denormal(signed))
    }

    pub fn effective_right(self) -> f64 {
        let signed = if self.right_phase.is_quadrature() {
            0.0
        } else {
            self.right_gain * self.right_phase.real_sign()
        };
        normalize_zero(flush_denormal(signed))
    }

    pub fn channel_power(self) -> f64 {
        self.left_gain * self.left_gain + self.right_gain * self.right_gain
    }

    pub fn complex_left(self) -> (f64, f64) {
        let rad = self.left_phase.degrees().to_radians();
        (
            normalize_zero(self.left_gain * rad.cos()),
            normalize_zero(self.left_gain * rad.sin()),
        )
    }

    pub fn complex_right(self) -> (f64, f64) {
        let rad = self.right_phase.degrees().to_radians();
        (
            normalize_zero(self.right_gain * rad.cos()),
            normalize_zero(self.right_gain * rad.sin()),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixMatrixSpec {
    pub schema_version: u32,
    pub layout: BedLayoutKind,
    pub standard: DownmixStandard,
    pub lfe_mode: LfeFoldMode,
    pub normalization: NormalizationMode,
    pub entries: BTreeMap<BedChannelId, ChannelFoldCoeff>,
}

impl DownmixMatrixSpec {
    pub fn build(
        layout: BedLayoutKind,
        standard: DownmixStandard,
        lfe_mode: LfeFoldMode,
        normalization: NormalizationMode,
    ) -> Result<Self, DownmixSpecError> {
        let lfe_gain = lfe_mode.resolve_gain()?;
        let mut entries = BTreeMap::new();
        for &channel in layout.channels() {
            let coeff = default_channel_coeff(channel, standard, lfe_gain);
            coeff.validate()?;
            entries.insert(channel, coeff);
        }
        let mut spec = Self {
            schema_version: SPEC_SCHEMA_VERSION,
            layout,
            standard,
            lfe_mode,
            normalization,
            entries,
        };
        spec.apply_normalization(normalization)?;
        spec.validate()?;
        Ok(spec)
    }

    fn apply_normalization(&mut self, mode: NormalizationMode) -> Result<(), DownmixSpecError> {
        match mode {
            NormalizationMode::None => Ok(()),
            NormalizationMode::PeakSafe => {
                let peak_l = self.worst_case_peak_left();
                let peak_r = self.worst_case_peak_right();
                let max_peak = peak_l.max(peak_r);
                if max_peak <= DENORMAL_THRESHOLD {
                    return Err(DownmixSpecError::ZeroEnergyMatrix);
                }
                if max_peak > MAX_TRUE_PEAK_HEADROOM_LINEAR {
                    let scale = MAX_TRUE_PEAK_HEADROOM_LINEAR / max_peak;
                    for coeff in self.entries.values_mut() {
                        coeff.left_gain = normalize_zero(flush_denormal(coeff.left_gain * scale));
                        coeff.right_gain = normalize_zero(flush_denormal(coeff.right_gain * scale));
                    }
                }
                Ok(())
            }
            NormalizationMode::EnergyPreserving => {
                let total_power = self.total_power_left() + self.total_power_right();
                if total_power <= DENORMAL_THRESHOLD {
                    return Err(DownmixSpecError::ZeroEnergyMatrix);
                }
                let target_power = 2.0 * UNITY_GAIN;
                let scale = (target_power / total_power).sqrt();
                for coeff in self.entries.values_mut() {
                    coeff.left_gain = normalize_zero(flush_denormal(coeff.left_gain * scale));
                    coeff.right_gain = normalize_zero(flush_denormal(coeff.right_gain * scale));
                }
                Ok(())
            }
        }
    }

    pub fn validate(&self) -> Result<(), DownmixSpecError> {
        let expected_channels = self.layout.channels();
        if self.entries.len() > MAX_BED_CHANNELS {
            return Err(DownmixSpecError::ChannelCountMismatch {
                layout: self.layout,
                expected: expected_channels.len(),
                actual: self.entries.len(),
            });
        }
        let expected_set: BTreeSet<BedChannelId> = expected_channels.iter().copied().collect();
        for &channel in &expected_set {
            if !self.entries.contains_key(&channel) {
                return Err(DownmixSpecError::MissingChannelEntry {
                    layout: self.layout,
                    channel,
                });
            }
        }
        for (&channel, coeff) in &self.entries {
            if !expected_set.contains(&channel) {
                return Err(DownmixSpecError::UnexpectedChannelForLayout {
                    layout: self.layout,
                    channel,
                });
            }
            coeff.validate()?;
        }
        if self.total_power_left() + self.total_power_right() <= DENORMAL_THRESHOLD {
            return Err(DownmixSpecError::ZeroEnergyMatrix);
        }
        Ok(())
    }

    pub fn entry(&self, channel: BedChannelId) -> Option<&ChannelFoldCoeff> {
        self.entries.get(&channel)
    }

    pub fn worst_case_peak_left(&self) -> f64 {
        self.entries.values().map(|c| c.left_gain.abs()).sum()
    }

    pub fn worst_case_peak_right(&self) -> f64 {
        self.entries.values().map(|c| c.right_gain.abs()).sum()
    }

    pub fn total_power_left(&self) -> f64 {
        self.entries
            .values()
            .map(|c| c.left_gain * c.left_gain)
            .sum()
    }

    pub fn total_power_right(&self) -> f64 {
        self.entries
            .values()
            .map(|c| c.right_gain * c.right_gain)
            .sum()
    }

    pub fn mono_sum_gain_for(&self, channel: BedChannelId) -> f64 {
        let Some(coeff) = self.entries.get(&channel) else {
            return 0.0;
        };
        let (lr, li) = coeff.complex_left();
        let (rr, ri) = coeff.complex_right();
        let sum_r = lr + rr;
        let sum_i = li + ri;
        normalize_zero(flush_denormal((sum_r * sum_r + sum_i * sum_i).sqrt()))
    }

    pub fn fold_frame(
        &self,
        frame: &[f64],
    ) -> Result<[f64; STEREO_CHANNEL_COUNT], DownmixSpecError> {
        let layout_channels = self.layout.channels();
        if frame.len() != layout_channels.len() {
            return Err(DownmixSpecError::ChannelCountMismatch {
                layout: self.layout,
                expected: layout_channels.len(),
                actual: frame.len(),
            });
        }
        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for (idx, (&channel, &sample)) in layout_channels.iter().zip(frame.iter()).enumerate() {
            if !sample.is_finite() {
                return Err(DownmixSpecError::NonFiniteAudioSample {
                    frame_index: 0,
                    channel_index: idx,
                });
            }
            let Some(coeff) = self.entries.get(&channel) else {
                return Err(DownmixSpecError::MissingChannelEntry {
                    layout: self.layout,
                    channel,
                });
            };
            let clean = flush_denormal(sample);
            out_l += clean * coeff.effective_left();
            out_r += clean * coeff.effective_right();
        }
        Ok([
            normalize_zero(flush_denormal(out_l)),
            normalize_zero(flush_denormal(out_r)),
        ])
    }

    pub fn fold_block(
        &self,
        frames: &[&[f64]],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<usize, DownmixSpecError> {
        let required = frames.len();
        if out_left.len() < required {
            return Err(DownmixSpecError::OutputBufferTooSmall {
                required,
                provided: out_left.len(),
            });
        }
        if out_right.len() < required {
            return Err(DownmixSpecError::OutputBufferTooSmall {
                required,
                provided: out_right.len(),
            });
        }
        let layout_channels = self.layout.channels();
        for (frame_idx, frame) in frames.iter().enumerate() {
            if frame.len() != layout_channels.len() {
                return Err(DownmixSpecError::ChannelCountMismatch {
                    layout: self.layout,
                    expected: layout_channels.len(),
                    actual: frame.len(),
                });
            }
            let mut sum_l = 0.0;
            let mut sum_r = 0.0;
            for (ch_idx, (&channel, &sample)) in
                layout_channels.iter().zip(frame.iter()).enumerate()
            {
                if !sample.is_finite() {
                    return Err(DownmixSpecError::NonFiniteAudioSample {
                        frame_index: frame_idx,
                        channel_index: ch_idx,
                    });
                }
                let Some(coeff) = self.entries.get(&channel) else {
                    return Err(DownmixSpecError::MissingChannelEntry {
                        layout: self.layout,
                        channel,
                    });
                };
                let clean = flush_denormal(sample);
                sum_l += clean * coeff.effective_left();
                sum_r += clean * coeff.effective_right();
            }
            out_left[frame_idx] = normalize_zero(flush_denormal(sum_l));
            out_right[frame_idx] = normalize_zero(flush_denormal(sum_r));
        }
        Ok(required)
    }

    pub fn fingerprint_fnv1a_64(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        hash = fnv1a_u32(hash, self.schema_version);
        hash = fnv1a_bytes(hash, self.layout.label_zh().as_bytes());
        hash = fnv1a_bytes(hash, self.standard.label_zh().as_bytes());
        hash = fnv1a_u8(hash, self.normalization as u8);
        for (&channel, coeff) in &self.entries {
            hash = fnv1a_bytes(hash, channel.code().as_bytes());
            hash = fnv1a_u64(hash, normalize_zero(coeff.left_gain).to_bits());
            hash = fnv1a_u64(hash, normalize_zero(coeff.right_gain).to_bits());
            hash = fnv1a_u8(hash, coeff.left_phase as u8);
            hash = fnv1a_u8(hash, coeff.right_phase as u8);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseDiagnosticReport {
    pub status: PhaseCheckStatus,
    pub mono_correlation: f64,
    pub left_right_power_balance_db: f64,
    pub has_left_right_asymmetry: bool,
    pub has_center_polarity_mismatch: bool,
    pub has_lfe_phase_hazard: bool,
    pub has_cancellation_risk: bool,
    pub phase_cancellation_channels: BTreeSet<BedChannelId>,
    pub peak_left_linear: f64,
    pub peak_right_linear: f64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalFoldAudit {
    pub frame_count: usize,
    pub stereo_rms_left: f64,
    pub stereo_rms_right: f64,
    pub stereo_peak_left: f64,
    pub stereo_peak_right: f64,
    pub mono_rms: f64,
    pub mono_cancellation_db: f64,
    pub correlation: f64,
    pub status: PhaseCheckStatus,
}

pub fn build_standard_matrix(
    layout: BedLayoutKind,
    standard: DownmixStandard,
) -> Result<DownmixMatrixSpec, DownmixSpecError> {
    DownmixMatrixSpec::build(layout, standard, LfeFoldMode::Mute, NormalizationMode::None)
}

pub fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

pub fn validate_matrix_symmetry(
    spec: &DownmixMatrixSpec,
    tolerance: f64,
) -> Result<bool, DownmixSpecError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(DownmixSpecError::InvalidTolerance { value: tolerance });
    }
    spec.validate()?;
    for (&channel, coeff) in &spec.entries {
        if let Some(mirror) = channel.mirror_pair() {
            let Some(mirror_coeff) = spec.entries.get(&mirror) else {
                return Ok(false);
            };
            let diff_l = (coeff.left_gain - mirror_coeff.right_gain).abs();
            let diff_r = (coeff.right_gain - mirror_coeff.left_gain).abs();
            if diff_l > tolerance || diff_r > tolerance {
                return Ok(false);
            }
        } else if (coeff.left_gain - coeff.right_gain).abs() > tolerance {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn validate_matrix_phase(
    spec: &DownmixMatrixSpec,
) -> Result<PhaseDiagnosticReport, DownmixSpecError> {
    spec.validate()?;
    let power_l = spec.total_power_left();
    let power_r = spec.total_power_right();
    let balance_db = if power_l <= DENORMAL_THRESHOLD || power_r <= DENORMAL_THRESHOLD {
        0.0
    } else {
        normalize_zero(10.0 * (power_l / power_r).log10())
    };
    let has_left_right_asymmetry = balance_db.abs() > 0.5;

    let mut has_center_polarity_mismatch = false;
    let mut has_lfe_phase_hazard = false;
    let mut phase_cancellation_channels = BTreeSet::new();
    let mut dot_real = 0.0;
    let mut norm_l_sq = 0.0;
    let mut norm_r_sq = 0.0;

    for (&channel, coeff) in &spec.entries {
        let (lr, li) = coeff.complex_left();
        let (rr, ri) = coeff.complex_right();
        dot_real += lr * rr + li * ri;
        norm_l_sq += lr * lr + li * li;
        norm_r_sq += rr * rr + ri * ri;

        let energy = coeff.channel_power();
        let phase_diff_deg =
            angular_diff_deg(coeff.left_phase.degrees(), coeff.right_phase.degrees());
        if channel.is_center()
            && energy > DENORMAL_THRESHOLD
            && phase_diff_deg > DEFAULT_PHASE_TOLERANCE_DEG
        {
            has_center_polarity_mismatch = true;
            phase_cancellation_channels.insert(channel);
        }
        if channel.is_lfe() && energy > DENORMAL_THRESHOLD {
            has_lfe_phase_hazard = true;
        }
        if energy > DENORMAL_THRESHOLD
            && coeff.left_gain > DENORMAL_THRESHOLD
            && coeff.right_gain > DENORMAL_THRESHOLD
            && phase_diff_deg >= 120.0
        {
            phase_cancellation_channels.insert(channel);
        }
    }

    let denom = (norm_l_sq * norm_r_sq).sqrt();
    let mono_correlation = if denom <= DENORMAL_THRESHOLD {
        0.0
    } else {
        normalize_zero((dot_real / denom).clamp(-1.0, 1.0))
    };

    let has_cancellation_risk = mono_correlation < MIN_MONO_CORRELATION_THRESHOLD
        || !phase_cancellation_channels.is_empty();

    let status =
        if has_center_polarity_mismatch || mono_correlation < MIN_MONO_CORRELATION_THRESHOLD {
            PhaseCheckStatus::Fail
        } else if has_lfe_phase_hazard
            || has_left_right_asymmetry
            || !phase_cancellation_channels.is_empty()
        {
            PhaseCheckStatus::Warning
        } else {
            PhaseCheckStatus::Pass
        };

    let summary_zh = match status {
        PhaseCheckStatus::Pass => "折混矩阵相位与左右声道能量分布均符合商业标准".to_string(),
        PhaseCheckStatus::Warning => {
            "折混矩阵存在轻度风险（如低频混入、非对称或正交相移）".to_string()
        }
        PhaseCheckStatus::Fail => "折混矩阵存在严重相位抵消风险或中置声道极性冲突".to_string(),
    };

    Ok(PhaseDiagnosticReport {
        status,
        mono_correlation,
        left_right_power_balance_db: balance_db,
        has_left_right_asymmetry,
        has_center_polarity_mismatch,
        has_lfe_phase_hazard,
        has_cancellation_risk,
        phase_cancellation_channels,
        peak_left_linear: normalize_zero(spec.worst_case_peak_left()),
        peak_right_linear: normalize_zero(spec.worst_case_peak_right()),
        summary_zh,
    })
}

pub fn audit_folded_stereo_signal(
    left: &[f64],
    right: &[f64],
    min_correlation: f64,
) -> Result<SignalFoldAudit, DownmixSpecError> {
    if !min_correlation.is_finite() || !(-1.0..=1.0).contains(&min_correlation) {
        return Err(DownmixSpecError::InvalidTolerance {
            value: min_correlation,
        });
    }
    if left.len() != right.len() {
        return Err(DownmixSpecError::MismatchedStereoBufferLength {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    if left.is_empty() {
        return Err(DownmixSpecError::EmptyAudioSignal);
    }

    let mut sum_l_sq = 0.0;
    let mut sum_r_sq = 0.0;
    let mut sum_lr = 0.0;
    let mut sum_mono_sq = 0.0;
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;

    for (idx, (&sl, &sr)) in left.iter().zip(right.iter()).enumerate() {
        if !sl.is_finite() {
            return Err(DownmixSpecError::NonFiniteAudioSample {
                frame_index: idx,
                channel_index: 0,
            });
        }
        if !sr.is_finite() {
            return Err(DownmixSpecError::NonFiniteAudioSample {
                frame_index: idx,
                channel_index: 1,
            });
        }
        let l = flush_denormal(sl);
        let r = flush_denormal(sr);
        sum_l_sq += l * l;
        sum_r_sq += r * r;
        sum_lr += l * r;
        let mono = 0.5 * (l + r);
        sum_mono_sq += mono * mono;
        peak_l = peak_l.max(l.abs());
        peak_r = peak_r.max(r.abs());
    }

    let count = left.len() as f64;
    let rms_l = normalize_zero((sum_l_sq / count).sqrt());
    let rms_r = normalize_zero((sum_r_sq / count).sqrt());
    let mono_rms = normalize_zero((sum_mono_sq / count).sqrt());
    let stereo_avg_rms = (0.5 * (sum_l_sq + sum_r_sq) / count).sqrt();

    let mono_cancellation_db = if stereo_avg_rms <= DENORMAL_THRESHOLD {
        0.0
    } else if mono_rms <= DENORMAL_THRESHOLD {
        -120.0
    } else {
        normalize_zero(20.0 * (mono_rms / stereo_avg_rms).log10())
    };

    let denom = (sum_l_sq * sum_r_sq).sqrt();
    let correlation = if denom <= DENORMAL_THRESHOLD {
        1.0
    } else {
        normalize_zero((sum_lr / denom).clamp(-1.0, 1.0))
    };

    let status = if correlation < min_correlation {
        PhaseCheckStatus::Fail
    } else if mono_cancellation_db < -6.0 {
        PhaseCheckStatus::Warning
    } else {
        PhaseCheckStatus::Pass
    };

    Ok(SignalFoldAudit {
        frame_count: left.len(),
        stereo_rms_left: rms_l,
        stereo_rms_right: rms_r,
        stereo_peak_left: normalize_zero(peak_l),
        stereo_peak_right: normalize_zero(peak_r),
        mono_rms,
        mono_cancellation_db,
        correlation,
        status,
    })
}

fn validate_coeff(
    channel: &'static str,
    field: &'static str,
    value: f64,
) -> Result<(), DownmixSpecError> {
    if !value.is_finite() {
        return Err(DownmixSpecError::NonFiniteCoefficient { channel, field });
    }
    if value < -MAX_MATRIX_COEFFICIENT_ABS || value > MAX_MATRIX_COEFFICIENT_ABS {
        return Err(DownmixSpecError::CoefficientOutOfRange {
            channel,
            value,
            min: -MAX_MATRIX_COEFFICIENT_ABS,
            max: MAX_MATRIX_COEFFICIENT_ABS,
        });
    }
    Ok(())
}

fn angular_diff_deg(a: f64, b: f64) -> f64 {
    let raw = (a - b).abs().rem_euclid(360.0);
    if raw > 180.0 { 360.0 - raw } else { raw }
}

fn default_channel_coeff(
    channel: BedChannelId,
    standard: DownmixStandard,
    lfe_gain: f64,
) -> ChannelFoldCoeff {
    match standard {
        DownmixStandard::ItuBs775LoRo => match channel {
            BedChannelId::L => ChannelFoldCoeff::new(
                channel,
                UNITY_GAIN,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::R => ChannelFoldCoeff::new(
                channel,
                0.0,
                UNITY_GAIN,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::C => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                INV_SQRT2,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lfe => ChannelFoldCoeff::new(
                channel,
                lfe_gain,
                lfe_gain,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lw
            | BedChannelId::Lss
            | BedChannelId::Lrs
            | BedChannelId::Ltf
            | BedChannelId::Ltm
            | BedChannelId::Ltr => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Rw
            | BedChannelId::Rss
            | BedChannelId::Rrs
            | BedChannelId::Rtf
            | BedChannelId::Rtm
            | BedChannelId::Rtr => ChannelFoldCoeff::new(
                channel,
                0.0,
                INV_SQRT2,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
        },
        DownmixStandard::DolbyAtmosLoRo => match channel {
            BedChannelId::L => ChannelFoldCoeff::new(
                channel,
                UNITY_GAIN,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::R => ChannelFoldCoeff::new(
                channel,
                0.0,
                UNITY_GAIN,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::C => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                INV_SQRT2,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lfe => ChannelFoldCoeff::new(
                channel,
                lfe_gain,
                lfe_gain,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lw | BedChannelId::Lss | BedChannelId::Lrs => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Rw | BedChannelId::Rss | BedChannelId::Rrs => ChannelFoldCoeff::new(
                channel,
                0.0,
                INV_SQRT2,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Ltf | BedChannelId::Ltm | BedChannelId::Ltr => ChannelFoldCoeff::new(
                channel,
                MINUS_4_5_DB,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Rtf | BedChannelId::Rtm | BedChannelId::Rtr => ChannelFoldCoeff::new(
                channel,
                0.0,
                MINUS_4_5_DB,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
        },
        DownmixStandard::DolbyProLogicLtRt => match channel {
            BedChannelId::L => ChannelFoldCoeff::new(
                channel,
                UNITY_GAIN,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::R => ChannelFoldCoeff::new(
                channel,
                0.0,
                UNITY_GAIN,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::C => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                INV_SQRT2,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lfe => ChannelFoldCoeff::new(
                channel,
                lfe_gain,
                lfe_gain,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lw
            | BedChannelId::Lss
            | BedChannelId::Lrs
            | BedChannelId::Ltf
            | BedChannelId::Ltm
            | BedChannelId::Ltr => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                INV_SQRT2,
                PhasePolarity::QuadraturePos90,
                PhasePolarity::QuadratureNeg90,
            ),
            BedChannelId::Rw
            | BedChannelId::Rss
            | BedChannelId::Rrs
            | BedChannelId::Rtf
            | BedChannelId::Rtm
            | BedChannelId::Rtr => ChannelFoldCoeff::new(
                channel,
                INV_SQRT2,
                INV_SQRT2,
                PhasePolarity::QuadratureNeg90,
                PhasePolarity::QuadraturePos90,
            ),
        },
        DownmixStandard::BroadcastEbuR128 => match channel {
            BedChannelId::L => ChannelFoldCoeff::new(
                channel,
                UNITY_GAIN,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::R => ChannelFoldCoeff::new(
                channel,
                0.0,
                UNITY_GAIN,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::C => ChannelFoldCoeff::new(
                channel,
                MINUS_4_5_DB,
                MINUS_4_5_DB,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lfe => ChannelFoldCoeff::new(
                channel,
                lfe_gain,
                lfe_gain,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Lw | BedChannelId::Lss | BedChannelId::Lrs => ChannelFoldCoeff::new(
                channel,
                MINUS_4_5_DB,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Rw | BedChannelId::Rss | BedChannelId::Rrs => ChannelFoldCoeff::new(
                channel,
                0.0,
                MINUS_4_5_DB,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Ltf | BedChannelId::Ltm | BedChannelId::Ltr => ChannelFoldCoeff::new(
                channel,
                MINUS_6_DB,
                0.0,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            BedChannelId::Rtf | BedChannelId::Rtm | BedChannelId::Rtr => ChannelFoldCoeff::new(
                channel,
                0.0,
                MINUS_6_DB,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
        },
        DownmixStandard::MonoSafeCheck => match channel {
            BedChannelId::Lfe => ChannelFoldCoeff::new(
                channel,
                lfe_gain,
                lfe_gain,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
            _ => ChannelFoldCoeff::new(
                channel,
                MINUS_6_DB,
                MINUS_6_DB,
                PhasePolarity::InPhase,
                PhasePolarity::InPhase,
            ),
        },
    }
}

fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_64_PRIME)
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash = fnv1a_u8(hash, byte);
    }
    hash
}

fn fnv1a_u32(hash: u64, value: u32) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
