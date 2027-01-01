use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{FRAC_1_SQRT_2, PI};
use std::fmt;

const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_LFE_FOLD_DB: f64 = -30.0;
const MAX_LFE_FOLD_DB: f64 = 6.0;
const MIN_LFE_CUTOFF_HZ: f64 = 20.0;
const MAX_LFE_CUTOFF_HZ: f64 = 250.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const ITU_SURROUND_LOUDNESS_WEIGHT_LINEAR: f64 = 1.188_502_227_437_018_5;
const POWER_EPSILON: f64 = 1.0e-12;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLabel {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Lw,
    Rw,
    Ltf,
    Rtf,
    Ltm,
    Rtm,
    Ltr,
    Rtr,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayer {
    Ear,
    Height,
    Lfe,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct DirectionVector {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl DirectionVector {
    pub fn from_angles_deg(azimuth_deg: f64, elevation_deg: f64) -> Self {
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        Self {
            x: az.sin() * cos_el,
            y: az.cos() * cos_el,
            z: el.sin(),
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let n = self.norm();
        if n <= POWER_EPSILON {
            Self {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        } else {
            Self {
                x: self.x / n,
                y: self.y / n,
                z: self.z / n,
            }
        }
    }
}

impl ChannelLabel {
    pub fn code(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Lw => "Lw",
            Self::Rw => "Rw",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltm => "Ltm",
            Self::Rtm => "Rtm",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub fn layer(self) -> ChannelLayer {
        match self {
            Self::Lfe => ChannelLayer::Lfe,
            Self::Ltf | Self::Rtf | Self::Ltm | Self::Rtm | Self::Ltr | Self::Rtr => {
                ChannelLayer::Height
            }
            Self::L
            | Self::R
            | Self::C
            | Self::Ls
            | Self::Rs
            | Self::Lrs
            | Self::Rrs
            | Self::Lw
            | Self::Rw => ChannelLayer::Ear,
        }
    }

    pub fn is_surround(self) -> bool {
        matches!(
            self,
            Self::Ls | Self::Rs | Self::Lrs | Self::Rrs | Self::Lw | Self::Rw
        )
    }

    pub fn is_top_mid(self) -> bool {
        matches!(self, Self::Ltm | Self::Rtm)
    }

    pub fn is_left_side(self) -> bool {
        matches!(
            self,
            Self::L | Self::Ls | Self::Lrs | Self::Lw | Self::Ltf | Self::Ltm | Self::Ltr
        )
    }

    pub fn direction(self) -> DirectionVector {
        match self {
            Self::L => DirectionVector::from_angles_deg(-30.0, 0.0),
            Self::R => DirectionVector::from_angles_deg(30.0, 0.0),
            Self::C => DirectionVector::from_angles_deg(0.0, 0.0),
            Self::Lfe => DirectionVector {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            Self::Ls => DirectionVector::from_angles_deg(-110.0, 0.0),
            Self::Rs => DirectionVector::from_angles_deg(110.0, 0.0),
            Self::Lrs => DirectionVector::from_angles_deg(-140.0, 0.0),
            Self::Rrs => DirectionVector::from_angles_deg(140.0, 0.0),
            Self::Lw => DirectionVector::from_angles_deg(-60.0, 0.0),
            Self::Rw => DirectionVector::from_angles_deg(60.0, 0.0),
            Self::Ltf => DirectionVector::from_angles_deg(-45.0, 45.0),
            Self::Rtf => DirectionVector::from_angles_deg(45.0, 45.0),
            Self::Ltm => DirectionVector::from_angles_deg(-90.0, 45.0),
            Self::Rtm => DirectionVector::from_angles_deg(90.0, 45.0),
            Self::Ltr => DirectionVector::from_angles_deg(-135.0, 45.0),
            Self::Rtr => DirectionVector::from_angles_deg(135.0, 45.0),
        }
    }
}

impl fmt::Display for ChannelLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayout {
    Stereo20,
    Quad40,
    Surround51,
    Surround71,
    Atmos514,
    Atmos712,
    Atmos714,
    Atmos916,
}

impl SpeakerLayout {
    pub fn name(self) -> &'static str {
        match self {
            Self::Stereo20 => "2.0",
            Self::Quad40 => "4.0",
            Self::Surround51 => "5.1",
            Self::Surround71 => "7.1",
            Self::Atmos514 => "5.1.4",
            Self::Atmos712 => "7.1.2",
            Self::Atmos714 => "7.1.4",
            Self::Atmos916 => "9.1.6",
        }
    }

    pub fn channels(self) -> Vec<ChannelLabel> {
        match self {
            Self::Stereo20 => vec![ChannelLabel::L, ChannelLabel::R],
            Self::Quad40 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
            ],
            Self::Surround51 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
            ],
            Self::Surround71 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
                ChannelLabel::Lrs,
                ChannelLabel::Rrs,
            ],
            Self::Atmos514 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
                ChannelLabel::Ltf,
                ChannelLabel::Rtf,
                ChannelLabel::Ltr,
                ChannelLabel::Rtr,
            ],
            Self::Atmos712 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
                ChannelLabel::Lrs,
                ChannelLabel::Rrs,
                ChannelLabel::Ltm,
                ChannelLabel::Rtm,
            ],
            Self::Atmos714 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
                ChannelLabel::Lrs,
                ChannelLabel::Rrs,
                ChannelLabel::Ltf,
                ChannelLabel::Rtf,
                ChannelLabel::Ltr,
                ChannelLabel::Rtr,
            ],
            Self::Atmos916 => vec![
                ChannelLabel::L,
                ChannelLabel::R,
                ChannelLabel::C,
                ChannelLabel::Lfe,
                ChannelLabel::Ls,
                ChannelLabel::Rs,
                ChannelLabel::Lrs,
                ChannelLabel::Rrs,
                ChannelLabel::Lw,
                ChannelLabel::Rw,
                ChannelLabel::Ltf,
                ChannelLabel::Rtf,
                ChannelLabel::Ltm,
                ChannelLabel::Rtm,
                ChannelLabel::Ltr,
                ChannelLabel::Rtr,
            ],
        }
    }

    pub fn channel_count(self) -> usize {
        self.channels().len()
    }

    pub fn contains(self, channel: ChannelLabel) -> bool {
        self.channels().contains(&channel)
    }

    pub fn has_lfe(self) -> bool {
        self.contains(ChannelLabel::Lfe)
    }

    pub fn has_height_channels(self) -> bool {
        self.channels()
            .iter()
            .any(|ch| ch.layer() == ChannelLayer::Height)
    }

    pub fn channel_index(self, channel: ChannelLabel) -> Option<usize> {
        self.channels().iter().position(|ch| *ch == channel)
    }
}

impl fmt::Display for SpeakerLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Polarity {
    Normal,
    Inverted,
}

impl Polarity {
    pub fn sign(self) -> f64 {
        match self {
            Self::Normal => 1.0,
            Self::Inverted => -1.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TrimParameters {
    pub surround_trim_db: f64,
    pub height_trim_db: f64,
    pub top_trim_db: f64,
    pub surround_polarity: Polarity,
    pub height_polarity: Polarity,
    pub top_polarity: Polarity,
    pub direct_render_override: bool,
}

impl Default for TrimParameters {
    fn default() -> Self {
        Self {
            surround_trim_db: 0.0,
            height_trim_db: 0.0,
            top_trim_db: 0.0,
            surround_polarity: Polarity::Normal,
            height_polarity: Polarity::Normal,
            top_polarity: Polarity::Normal,
            direct_render_override: false,
        }
    }
}

impl TrimParameters {
    pub fn validate(&self) -> Result<(), DownmixFoldingError> {
        validate_trim_value("环绕修剪", self.surround_trim_db)?;
        validate_trim_value("高度修剪", self.height_trim_db)?;
        validate_trim_value("顶置修剪", self.top_trim_db)?;
        Ok(())
    }

    pub fn linear_factor_for_channel(&self, channel: ChannelLabel) -> f64 {
        if channel.is_top_mid() {
            db_to_linear(self.top_trim_db) * self.top_polarity.sign()
        } else if channel.layer() == ChannelLayer::Height {
            db_to_linear(self.height_trim_db) * self.height_polarity.sign()
        } else if channel.is_surround() {
            db_to_linear(self.surround_trim_db) * self.surround_polarity.sign()
        } else {
            1.0
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixMode {
    LoRo,
    LtRt,
    Direct,
    StandardItuBs775,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum LfeRoutingPolicy {
    Drop,
    PassThroughToLfe,
    FoldToMainsWithLowPass { gain_db: f64, cutoff_hz: f64 },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhaseFoldingPolicy {
    InPhase,
    QuadratureLtRt,
    PolarityInvertedSurrounds,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum HeightFoldingPolicy {
    CollapseToEar,
    MidLayerBlend { ear_ratio: f64 },
    PreserveHeight,
    DropHeight,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnergyNormalizationMode {
    None,
    ConstantPower,
    ConstantAmplitude,
    LoudnessWeighted,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BedChannelMetadata {
    pub channel: ChannelLabel,
    pub trim_gain_db: f64,
    pub polarity: Polarity,
    pub muted: bool,
}

impl BedChannelMetadata {
    pub fn validate(&self) -> Result<(), DownmixFoldingError> {
        validate_trim_value("床轨修剪", self.trim_gain_db)
    }

    pub fn effective_gain(&self) -> f64 {
        if self.muted {
            0.0
        } else {
            db_to_linear(self.trim_gain_db) * self.polarity.sign()
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ObjectPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl ObjectPosition {
    pub fn validate(&self, object_id: u32) -> Result<(), DownmixFoldingError> {
        if !self.x.is_finite() || !(-1.0..=1.0).contains(&self.x) {
            return Err(DownmixFoldingError::InvalidObjectPosition {
                object_id,
                axis: "X轴".to_string(),
                value: self.x,
            });
        }
        if !self.y.is_finite() || !(-1.0..=1.0).contains(&self.y) {
            return Err(DownmixFoldingError::InvalidObjectPosition {
                object_id,
                axis: "Y轴".to_string(),
                value: self.y,
            });
        }
        if !self.z.is_finite() || !(0.0..=1.0).contains(&self.z) {
            return Err(DownmixFoldingError::InvalidObjectPosition {
                object_id,
                axis: "Z轴".to_string(),
                value: self.z,
            });
        }
        Ok(())
    }

    pub fn to_direction_vector(self) -> DirectionVector {
        let raw = DirectionVector {
            x: self.x,
            y: self.y,
            z: self.z,
        };
        let norm = raw.norm();
        if norm <= POWER_EPSILON {
            DirectionVector {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            }
        } else {
            raw.normalized()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectRenderMetadata {
    pub object_id: u32,
    pub position: ObjectPosition,
    pub divergence: f64,
    pub gain_db: f64,
    pub polarity: Polarity,
    pub snap_to_speaker: bool,
    pub excluded_channels: BTreeSet<ChannelLabel>,
}

impl ObjectRenderMetadata {
    pub fn validate(&self) -> Result<(), DownmixFoldingError> {
        self.position.validate(self.object_id)?;
        if !self.divergence.is_finite() || !(0.0..=1.0).contains(&self.divergence) {
            return Err(DownmixFoldingError::InvalidObjectParameter {
                object_id: self.object_id,
                detail: format!("扩散度必须位于 [0.0, 1.0] 内，当前值为 {}", self.divergence),
            });
        }
        if !self.gain_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&self.gain_db) {
            return Err(DownmixFoldingError::InvalidObjectParameter {
                object_id: self.object_id,
                detail: format!(
                    "增益必须位于 [{}, {}] 分贝内，当前值为 {}",
                    MIN_TRIM_DB, MAX_TRIM_DB, self.gain_db
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectFrameSample {
    pub metadata: ObjectRenderMetadata,
    pub sample: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixConfig {
    pub source_layout: SpeakerLayout,
    pub target_layout: SpeakerLayout,
    pub mode: DownmixMode,
    pub trims: TrimParameters,
    pub lfe_policy: LfeRoutingPolicy,
    pub phase_policy: PhaseFoldingPolicy,
    pub height_policy: HeightFoldingPolicy,
    pub normalization: EnergyNormalizationMode,
    pub max_coefficient_gain_linear: f64,
    pub energy_tolerance: f64,
    pub bed_overrides: BTreeMap<ChannelLabel, BedChannelMetadata>,
}

impl DownmixConfig {
    pub fn new(
        source_layout: SpeakerLayout,
        target_layout: SpeakerLayout,
        mode: DownmixMode,
    ) -> Self {
        let phase_policy = match mode {
            DownmixMode::LtRt => PhaseFoldingPolicy::QuadratureLtRt,
            DownmixMode::LoRo | DownmixMode::Direct | DownmixMode::StandardItuBs775 => {
                PhaseFoldingPolicy::InPhase
            }
        };
        Self {
            source_layout,
            target_layout,
            mode,
            trims: TrimParameters::default(),
            lfe_policy: LfeRoutingPolicy::PassThroughToLfe,
            phase_policy,
            height_policy: HeightFoldingPolicy::PreserveHeight,
            normalization: EnergyNormalizationMode::ConstantPower,
            max_coefficient_gain_linear: 4.0,
            energy_tolerance: 1.0e-5,
            bed_overrides: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), DownmixFoldingError> {
        if self.target_layout.channel_count() == 0 {
            return Err(DownmixFoldingError::EmptyTargetLayout);
        }
        self.trims.validate()?;
        if let LfeRoutingPolicy::FoldToMainsWithLowPass { gain_db, cutoff_hz } = self.lfe_policy {
            if !gain_db.is_finite() || !(MIN_LFE_FOLD_DB..=MAX_LFE_FOLD_DB).contains(&gain_db) {
                return Err(DownmixFoldingError::InvalidLfeParameter {
                    detail: format!(
                        "折叠增益必须在 [{}, {}] 分贝内，当前值为 {}",
                        MIN_LFE_FOLD_DB, MAX_LFE_FOLD_DB, gain_db
                    ),
                });
            }
            if !cutoff_hz.is_finite()
                || !(MIN_LFE_CUTOFF_HZ..=MAX_LFE_CUTOFF_HZ).contains(&cutoff_hz)
            {
                return Err(DownmixFoldingError::InvalidLfeParameter {
                    detail: format!(
                        "低通截止频率必须在 [{}, {}] 赫兹内，当前值为 {}",
                        MIN_LFE_CUTOFF_HZ, MAX_LFE_CUTOFF_HZ, cutoff_hz
                    ),
                });
            }
        }
        if let HeightFoldingPolicy::MidLayerBlend { ear_ratio } = self.height_policy {
            if !ear_ratio.is_finite() || !(0.0..=1.0).contains(&ear_ratio) {
                return Err(DownmixFoldingError::InvalidHeightBlendRatio { ratio: ear_ratio });
            }
        }
        if !self.max_coefficient_gain_linear.is_finite() || self.max_coefficient_gain_linear <= 0.0
        {
            return Err(DownmixFoldingError::InvalidCoefficientBound {
                max_gain: self.max_coefficient_gain_linear,
            });
        }
        if !self.energy_tolerance.is_finite() || self.energy_tolerance <= 0.0 {
            return Err(DownmixFoldingError::InvalidNormalizationTolerance {
                tolerance: self.energy_tolerance,
            });
        }
        for (channel, meta) in &self.bed_overrides {
            if !self.source_layout.contains(*channel) {
                return Err(DownmixFoldingError::UnknownSourceChannel {
                    channel: *channel,
                    layout: self.source_layout,
                });
            }
            if meta.channel != *channel {
                return Err(DownmixFoldingError::UnknownSourceChannel {
                    channel: meta.channel,
                    layout: self.source_layout,
                });
            }
            meta.validate()?;
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FoldingMatrixCell {
    pub source: ChannelLabel,
    pub target: ChannelLabel,
    pub gain: f64,
    pub quadrature_gain: f64,
    pub phase_degrees: f64,
}

impl FoldingMatrixCell {
    pub fn magnitude(self) -> f64 {
        (self.gain * self.gain + self.quadrature_gain * self.quadrature_gain).sqrt()
    }

    pub fn power(self) -> f64 {
        self.gain * self.gain + self.quadrature_gain * self.quadrature_gain
    }

    pub fn effective_real_projection(self) -> f64 {
        self.gain + self.quadrature_gain
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixFoldingMatrix {
    pub source_layout: SpeakerLayout,
    pub target_layout: SpeakerLayout,
    pub mode: DownmixMode,
    pub weights: BTreeMap<(ChannelLabel, ChannelLabel), FoldingMatrixCell>,
}

impl DownmixFoldingMatrix {
    pub fn cell(&self, source: ChannelLabel, target: ChannelLabel) -> Option<FoldingMatrixCell> {
        self.weights.get(&(source, target)).copied()
    }

    pub fn row_cells(&self, source: ChannelLabel) -> Vec<FoldingMatrixCell> {
        self.weights
            .values()
            .filter(|cell| cell.source == source)
            .copied()
            .collect()
    }

    pub fn row_power(&self, source: ChannelLabel) -> f64 {
        self.row_cells(source).iter().map(|c| c.power()).sum()
    }

    pub fn row_l1_sum(&self, source: ChannelLabel) -> f64 {
        self.row_cells(source)
            .iter()
            .map(|c| c.gain.abs() + c.quadrature_gain.abs())
            .sum()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MatrixAuditReport {
    pub source_row_powers: BTreeMap<ChannelLabel, f64>,
    pub max_cell_magnitude: f64,
    pub lfe_folded_to_mains: bool,
    pub height_channels_folded: usize,
    pub total_active_cells: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixFrameOutput {
    pub samples: BTreeMap<ChannelLabel, f64>,
    pub input_energy: f64,
    pub output_energy: f64,
    pub energy_ratio: f64,
    pub peak_amplitude: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DownmixBlockOutput {
    pub frames: Vec<DownmixFrameOutput>,
    pub total_input_energy: f64,
    pub total_output_energy: f64,
    pub block_energy_ratio: f64,
    pub max_peak_amplitude: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DownmixFoldingError {
    InvalidTrimGain {
        name: String,
        value_db: f64,
    },
    InvalidLfeParameter {
        detail: String,
    },
    InvalidHeightBlendRatio {
        ratio: f64,
    },
    InvalidNormalizationTolerance {
        tolerance: f64,
    },
    InvalidCoefficientBound {
        max_gain: f64,
    },
    NonFiniteSample {
        source: String,
    },
    InvalidObjectPosition {
        object_id: u32,
        axis: String,
        value: f64,
    },
    InvalidObjectParameter {
        object_id: u32,
        detail: String,
    },
    MatrixCoefficientOutOfRange {
        source: ChannelLabel,
        target: ChannelLabel,
        magnitude: f64,
        limit: f64,
    },
    EnergyConservationViolation {
        source: ChannelLabel,
        actual_power: f64,
        expected_power: f64,
        tolerance: f64,
    },
    UnknownSourceChannel {
        channel: ChannelLabel,
        layout: SpeakerLayout,
    },
    FrameCountMismatch {
        bed_frames: usize,
        object_frames: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyTargetLayout,
}

impl fmt::Display for DownmixFoldingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrimGain { name, value_db } => write!(
                f,
                "修剪增益参数无效（{}：{} 分贝），允许范围为 [{}, {}] 分贝",
                name, value_db, MIN_TRIM_DB, MAX_TRIM_DB
            ),
            Self::InvalidLfeParameter { detail } => {
                write!(f, "低频效果声道路由参数无效：{}", detail)
            }
            Self::InvalidHeightBlendRatio { ratio } => write!(
                f,
                "高度层混合比例无效（{}），必须为 [0.0, 1.0] 范围内的有限数值",
                ratio
            ),
            Self::InvalidNormalizationTolerance { tolerance } => write!(
                f,
                "能量守恒容差无效（{}），必须为大于零的有限数值",
                tolerance
            ),
            Self::InvalidCoefficientBound { max_gain } => write!(
                f,
                "折叠矩阵系数上限无效（{}），必须为大于零的有限数值",
                max_gain
            ),
            Self::NonFiniteSample { source } => {
                write!(f, "输入音频采样包含非有限数值（{}）", source)
            }
            Self::InvalidObjectPosition {
                object_id,
                axis,
                value,
            } => write!(
                f,
                "音频对象 {} 的空间坐标 {} 无效（{}），超出规范允许范围",
                object_id, axis, value
            ),
            Self::InvalidObjectParameter { object_id, detail } => {
                write!(f, "音频对象 {} 参数无效：{}", object_id, detail)
            }
            Self::MatrixCoefficientOutOfRange {
                source,
                target,
                magnitude,
                limit,
            } => write!(
                f,
                "折叠矩阵系数超限（源声道 {} 至目标声道 {}：幅度 {} 超过上限 {}）",
                source, target, magnitude, limit
            ),
            Self::EnergyConservationViolation {
                source,
                actual_power,
                expected_power,
                tolerance,
            } => write!(
                f,
                "源声道 {} 折叠能量未守恒（实际功率 {}，期望功率 {}，允许容差 {}）",
                source, actual_power, expected_power, tolerance
            ),
            Self::UnknownSourceChannel { channel, layout } => {
                write!(f, "声道 {} 不属于源扬声器布局 {}", channel, layout)
            }
            Self::FrameCountMismatch {
                bed_frames,
                object_frames,
            } => write!(
                f,
                "多帧下混输入帧数不一致（床轨帧数 {}，对象帧数 {}）",
                bed_frames, object_frames
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效（{} 赫兹），允许范围为 [{}, {}] 赫兹",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::EmptyTargetLayout => write!(f, "目标扬声器布局不包含任何可用声道"),
        }
    }
}

impl std::error::Error for DownmixFoldingError {}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn validate_trim_value(name: &str, value_db: f64) -> Result<(), DownmixFoldingError> {
    if !value_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&value_db) {
        return Err(DownmixFoldingError::InvalidTrimGain {
            name: name.to_string(),
            value_db,
        });
    }
    Ok(())
}

fn add_cell_entry(
    entries: &mut BTreeMap<ChannelLabel, (f64, f64, f64)>,
    target: ChannelLabel,
    gain: f64,
    quadrature_gain: f64,
    phase_degrees: f64,
) {
    let slot = entries.entry(target).or_insert((0.0, 0.0, 0.0));
    slot.0 += gain;
    slot.1 += quadrature_gain;
    slot.2 = phase_degrees;
}

fn resolve_ear_target_for_height(
    source: ChannelLabel,
    target_layout: SpeakerLayout,
) -> ChannelLabel {
    match source {
        ChannelLabel::Ltf => ChannelLabel::L,
        ChannelLabel::Rtf => ChannelLabel::R,
        ChannelLabel::Ltm => {
            if target_layout.contains(ChannelLabel::Ls) {
                ChannelLabel::Ls
            } else {
                ChannelLabel::L
            }
        }
        ChannelLabel::Rtm => {
            if target_layout.contains(ChannelLabel::Rs) {
                ChannelLabel::Rs
            } else {
                ChannelLabel::R
            }
        }
        ChannelLabel::Ltr => {
            if target_layout.contains(ChannelLabel::Lrs) {
                ChannelLabel::Lrs
            } else if target_layout.contains(ChannelLabel::Ls) {
                ChannelLabel::Ls
            } else {
                ChannelLabel::L
            }
        }
        ChannelLabel::Rtr => {
            if target_layout.contains(ChannelLabel::Rrs) {
                ChannelLabel::Rrs
            } else if target_layout.contains(ChannelLabel::Rs) {
                ChannelLabel::Rs
            } else {
                ChannelLabel::R
            }
        }
        other => other,
    }
}

fn route_source_raw(
    source: ChannelLabel,
    config: &DownmixConfig,
) -> BTreeMap<ChannelLabel, (f64, f64, f64)> {
    let mut entries = BTreeMap::new();
    let target = config.target_layout;

    if source == ChannelLabel::Lfe {
        match config.lfe_policy {
            LfeRoutingPolicy::Drop => {}
            LfeRoutingPolicy::PassThroughToLfe => {
                if target.has_lfe() {
                    add_cell_entry(&mut entries, ChannelLabel::Lfe, 1.0, 0.0, 0.0);
                }
            }
            LfeRoutingPolicy::FoldToMainsWithLowPass { gain_db, .. } => {
                if target.has_lfe() {
                    add_cell_entry(&mut entries, ChannelLabel::Lfe, 1.0, 0.0, 0.0);
                } else {
                    let g = db_to_linear(gain_db) * FRAC_1_SQRT_2;
                    add_cell_entry(&mut entries, ChannelLabel::L, g, 0.0, 0.0);
                    add_cell_entry(&mut entries, ChannelLabel::R, g, 0.0, 0.0);
                }
            }
        }
        return entries;
    }

    if source.layer() == ChannelLayer::Height {
        match config.height_policy {
            HeightFoldingPolicy::DropHeight => return entries,
            HeightFoldingPolicy::PreserveHeight => {
                if target.contains(source) {
                    add_cell_entry(&mut entries, source, 1.0, 0.0, 0.0);
                    return entries;
                }
                if target.has_height_channels() {
                    match source {
                        ChannelLabel::Ltf | ChannelLabel::Ltr
                            if target.contains(ChannelLabel::Ltm) =>
                        {
                            add_cell_entry(&mut entries, ChannelLabel::Ltm, 1.0, 0.0, 0.0);
                            return entries;
                        }
                        ChannelLabel::Rtf | ChannelLabel::Rtr
                            if target.contains(ChannelLabel::Rtm) =>
                        {
                            add_cell_entry(&mut entries, ChannelLabel::Rtm, 1.0, 0.0, 0.0);
                            return entries;
                        }
                        ChannelLabel::Ltm
                            if target.contains(ChannelLabel::Ltf)
                                && target.contains(ChannelLabel::Ltr) =>
                        {
                            add_cell_entry(
                                &mut entries,
                                ChannelLabel::Ltf,
                                FRAC_1_SQRT_2,
                                0.0,
                                0.0,
                            );
                            add_cell_entry(
                                &mut entries,
                                ChannelLabel::Ltr,
                                FRAC_1_SQRT_2,
                                0.0,
                                0.0,
                            );
                            return entries;
                        }
                        ChannelLabel::Rtm
                            if target.contains(ChannelLabel::Rtf)
                                && target.contains(ChannelLabel::Rtr) =>
                        {
                            add_cell_entry(
                                &mut entries,
                                ChannelLabel::Rtf,
                                FRAC_1_SQRT_2,
                                0.0,
                                0.0,
                            );
                            add_cell_entry(
                                &mut entries,
                                ChannelLabel::Rtr,
                                FRAC_1_SQRT_2,
                                0.0,
                                0.0,
                            );
                            return entries;
                        }
                        _ => {}
                    }
                }
                let ear_ch = resolve_ear_target_for_height(source, target);
                add_cell_entry(&mut entries, ear_ch, 1.0, 0.0, 0.0);
                return entries;
            }
            HeightFoldingPolicy::CollapseToEar => {
                let ear_ch = resolve_ear_target_for_height(source, target);
                add_cell_entry(&mut entries, ear_ch, 1.0, 0.0, 0.0);
                return entries;
            }
            HeightFoldingPolicy::MidLayerBlend { ear_ratio } => {
                let primary_front = if source.is_left_side() {
                    ChannelLabel::L
                } else {
                    ChannelLabel::R
                };
                let surround_ch = if source.is_left_side() {
                    ChannelLabel::Ls
                } else {
                    ChannelLabel::Rs
                };
                if target.contains(surround_ch) {
                    let front_gain = ear_ratio.sqrt();
                    let surround_gain = (1.0 - ear_ratio).sqrt();
                    if front_gain > POWER_EPSILON {
                        add_cell_entry(&mut entries, primary_front, front_gain, 0.0, 0.0);
                    }
                    if surround_gain > POWER_EPSILON {
                        add_cell_entry(&mut entries, surround_ch, surround_gain, 0.0, 0.0);
                    }
                } else {
                    add_cell_entry(&mut entries, primary_front, 1.0, 0.0, 0.0);
                }
                return entries;
            }
        }
    }

    if target.contains(source) {
        add_cell_entry(&mut entries, source, 1.0, 0.0, 0.0);
        return entries;
    }

    match source {
        ChannelLabel::C => {
            let g = match config.mode {
                DownmixMode::Direct => 0.5,
                DownmixMode::LoRo | DownmixMode::LtRt | DownmixMode::StandardItuBs775 => {
                    FRAC_1_SQRT_2
                }
            };
            add_cell_entry(&mut entries, ChannelLabel::L, g, 0.0, 0.0);
            add_cell_entry(&mut entries, ChannelLabel::R, g, 0.0, 0.0);
        }
        ChannelLabel::Lw => {
            if target.contains(ChannelLabel::Ls) {
                add_cell_entry(&mut entries, ChannelLabel::L, FRAC_1_SQRT_2, 0.0, 0.0);
                add_cell_entry(&mut entries, ChannelLabel::Ls, FRAC_1_SQRT_2, 0.0, 0.0);
            } else {
                add_cell_entry(&mut entries, ChannelLabel::L, FRAC_1_SQRT_2, 0.0, 0.0);
            }
        }
        ChannelLabel::Rw => {
            if target.contains(ChannelLabel::Rs) {
                add_cell_entry(&mut entries, ChannelLabel::R, FRAC_1_SQRT_2, 0.0, 0.0);
                add_cell_entry(&mut entries, ChannelLabel::Rs, FRAC_1_SQRT_2, 0.0, 0.0);
            } else {
                add_cell_entry(&mut entries, ChannelLabel::R, FRAC_1_SQRT_2, 0.0, 0.0);
            }
        }
        ChannelLabel::Lrs => {
            if target.contains(ChannelLabel::Ls) {
                add_cell_entry(&mut entries, ChannelLabel::Ls, 1.0, 0.0, 0.0);
            } else {
                route_surround_to_stereo(&mut entries, ChannelLabel::L, true, config);
            }
        }
        ChannelLabel::Rrs => {
            if target.contains(ChannelLabel::Rs) {
                add_cell_entry(&mut entries, ChannelLabel::Rs, 1.0, 0.0, 0.0);
            } else {
                route_surround_to_stereo(&mut entries, ChannelLabel::R, false, config);
            }
        }
        ChannelLabel::Ls => {
            route_surround_to_stereo(&mut entries, ChannelLabel::L, true, config);
        }
        ChannelLabel::Rs => {
            route_surround_to_stereo(&mut entries, ChannelLabel::R, false, config);
        }
        ChannelLabel::L | ChannelLabel::R => {
            add_cell_entry(&mut entries, source, 1.0, 0.0, 0.0);
        }
        ChannelLabel::Lfe
        | ChannelLabel::Ltf
        | ChannelLabel::Rtf
        | ChannelLabel::Ltm
        | ChannelLabel::Rtm
        | ChannelLabel::Ltr
        | ChannelLabel::Rtr => {}
    }

    entries
}

fn route_surround_to_stereo(
    entries: &mut BTreeMap<ChannelLabel, (f64, f64, f64)>,
    target_channel: ChannelLabel,
    is_left: bool,
    config: &DownmixConfig,
) {
    let use_quadrature = config.mode == DownmixMode::LtRt
        || config.phase_policy == PhaseFoldingPolicy::QuadratureLtRt;
    if use_quadrature {
        let sign = if is_left { 1.0 } else { -1.0 };
        let phase = if is_left { 90.0 } else { -90.0 };
        add_cell_entry(entries, target_channel, 0.0, sign * FRAC_1_SQRT_2, phase);
    } else {
        let base_gain = match config.mode {
            DownmixMode::Direct => 0.5,
            DownmixMode::LoRo | DownmixMode::StandardItuBs775 | DownmixMode::LtRt => FRAC_1_SQRT_2,
        };
        let (gain, phase) = if config.phase_policy == PhaseFoldingPolicy::PolarityInvertedSurrounds
        {
            (-base_gain, 180.0)
        } else {
            (base_gain, 0.0)
        };
        add_cell_entry(entries, target_channel, gain, 0.0, phase);
    }
}

pub fn build_downmix_folding_matrix(
    config: &DownmixConfig,
) -> Result<DownmixFoldingMatrix, DownmixFoldingError> {
    config.validate()?;
    let mut weights = BTreeMap::new();

    for source in config.source_layout.channels() {
        let raw_entries = route_source_raw(source, config);
        if raw_entries.is_empty() {
            continue;
        }

        let is_direct_pass = raw_entries.len() == 1
            && raw_entries.contains_key(&source)
            && config.trims.direct_render_override;
        let trim_factor = if is_direct_pass || source == ChannelLabel::Lfe {
            1.0
        } else {
            config.trims.linear_factor_for_channel(source)
        };
        let bed_override_factor = config
            .bed_overrides
            .get(&source)
            .map_or(1.0, BedChannelMetadata::effective_gain);

        let mut scaled: Vec<FoldingMatrixCell> = raw_entries
            .into_iter()
            .map(|(target, (g, q, phase))| {
                let total_factor = trim_factor * bed_override_factor;
                let final_phase = if total_factor < 0.0 {
                    normalize_phase_deg(phase + 180.0)
                } else {
                    normalize_phase_deg(phase)
                };
                FoldingMatrixCell {
                    source,
                    target,
                    gain: g * total_factor,
                    quadrature_gain: q * total_factor,
                    phase_degrees: final_phase,
                }
            })
            .collect();

        if source != ChannelLabel::Lfe {
            apply_row_normalization(&mut scaled, source, config.normalization);
        }

        for cell in scaled {
            if cell.magnitude() <= POWER_EPSILON {
                continue;
            }
            if !cell.gain.is_finite() || !cell.quadrature_gain.is_finite() {
                return Err(DownmixFoldingError::NonFiniteSample {
                    source: format!("矩阵单元 {}->{}", cell.source, cell.target),
                });
            }
            if cell.magnitude() > config.max_coefficient_gain_linear {
                return Err(DownmixFoldingError::MatrixCoefficientOutOfRange {
                    source: cell.source,
                    target: cell.target,
                    magnitude: cell.magnitude(),
                    limit: config.max_coefficient_gain_linear,
                });
            }
            weights.insert((cell.source, cell.target), cell);
        }
    }

    Ok(DownmixFoldingMatrix {
        source_layout: config.source_layout,
        target_layout: config.target_layout,
        mode: config.mode,
        weights,
    })
}

fn normalize_phase_deg(phase: f64) -> f64 {
    let mut p = phase % 360.0;
    if p > 180.0 {
        p -= 360.0;
    } else if p <= -180.0 {
        p += 360.0;
    }
    if p.abs() <= POWER_EPSILON { 0.0 } else { p }
}

fn apply_row_normalization(
    cells: &mut [FoldingMatrixCell],
    source: ChannelLabel,
    normalization: EnergyNormalizationMode,
) {
    match normalization {
        EnergyNormalizationMode::None => {}
        EnergyNormalizationMode::ConstantPower => {
            let power: f64 = cells.iter().map(|c| c.power()).sum();
            if power > POWER_EPSILON {
                let scale = 1.0 / power.sqrt();
                for cell in cells {
                    cell.gain *= scale;
                    cell.quadrature_gain *= scale;
                }
            }
        }
        EnergyNormalizationMode::ConstantAmplitude => {
            let l1: f64 = cells
                .iter()
                .map(|c| c.gain.abs() + c.quadrature_gain.abs())
                .sum();
            if l1 > POWER_EPSILON {
                let scale = 1.0 / l1;
                for cell in cells {
                    cell.gain *= scale;
                    cell.quadrature_gain *= scale;
                }
            }
        }
        EnergyNormalizationMode::LoudnessWeighted => {
            let loudness_w = if source.is_surround() {
                ITU_SURROUND_LOUDNESS_WEIGHT_LINEAR
            } else {
                1.0
            };
            let power: f64 = cells.iter().map(|c| c.power()).sum();
            if power > POWER_EPSILON {
                let scale = loudness_w / power.sqrt();
                for cell in cells {
                    cell.gain *= scale;
                    cell.quadrature_gain *= scale;
                }
            }
        }
    }
}

pub fn validate_folding_matrix(
    matrix: &DownmixFoldingMatrix,
    config: &DownmixConfig,
) -> Result<MatrixAuditReport, DownmixFoldingError> {
    config.validate()?;
    let mut source_row_powers = BTreeMap::new();
    let mut max_cell_magnitude = 0.0_f64;
    let mut lfe_folded_to_mains = false;
    let mut height_channels_folded = 0_usize;

    for cell in matrix.weights.values() {
        if !cell.gain.is_finite() || !cell.quadrature_gain.is_finite() {
            return Err(DownmixFoldingError::NonFiniteSample {
                source: format!("矩阵单元 {}->{}", cell.source, cell.target),
            });
        }
        let mag = cell.magnitude();
        if mag > config.max_coefficient_gain_linear {
            return Err(DownmixFoldingError::MatrixCoefficientOutOfRange {
                source: cell.source,
                target: cell.target,
                magnitude: mag,
                limit: config.max_coefficient_gain_linear,
            });
        }
        if mag > max_cell_magnitude {
            max_cell_magnitude = mag;
        }
        if cell.source == ChannelLabel::Lfe
            && (cell.target == ChannelLabel::L || cell.target == ChannelLabel::R)
        {
            lfe_folded_to_mains = true;
        }
    }

    for source in config.source_layout.channels() {
        let row_power = matrix.row_power(source);
        source_row_powers.insert(source, row_power);

        if source.layer() == ChannelLayer::Height {
            let cells = matrix.row_cells(source);
            let folded_to_ear = cells
                .iter()
                .any(|c| c.target.layer() == ChannelLayer::Ear && c.magnitude() > POWER_EPSILON);
            if folded_to_ear {
                height_channels_folded += 1;
            }
        }

        if source == ChannelLabel::Lfe {
            continue;
        }
        let is_muted = config
            .bed_overrides
            .get(&source)
            .is_some_and(|meta| meta.muted);
        let is_dropped_height = source.layer() == ChannelLayer::Height
            && config.height_policy == HeightFoldingPolicy::DropHeight;
        if is_muted || is_dropped_height {
            continue;
        }

        match config.normalization {
            EnergyNormalizationMode::ConstantPower => {
                if (row_power - 1.0).abs() > config.energy_tolerance {
                    return Err(DownmixFoldingError::EnergyConservationViolation {
                        source,
                        actual_power: row_power,
                        expected_power: 1.0,
                        tolerance: config.energy_tolerance,
                    });
                }
            }
            EnergyNormalizationMode::LoudnessWeighted => {
                let expected = if source.is_surround() {
                    ITU_SURROUND_LOUDNESS_WEIGHT_LINEAR * ITU_SURROUND_LOUDNESS_WEIGHT_LINEAR
                } else {
                    1.0
                };
                if (row_power - expected).abs() > config.energy_tolerance {
                    return Err(DownmixFoldingError::EnergyConservationViolation {
                        source,
                        actual_power: row_power,
                        expected_power: expected,
                        tolerance: config.energy_tolerance,
                    });
                }
            }
            EnergyNormalizationMode::ConstantAmplitude => {
                let l1 = matrix.row_l1_sum(source);
                if (l1 - 1.0).abs() > config.energy_tolerance {
                    return Err(DownmixFoldingError::EnergyConservationViolation {
                        source,
                        actual_power: l1,
                        expected_power: 1.0,
                        tolerance: config.energy_tolerance,
                    });
                }
            }
            EnergyNormalizationMode::None => {}
        }
    }

    Ok(MatrixAuditReport {
        source_row_powers,
        max_cell_magnitude,
        lfe_folded_to_mains,
        height_channels_folded,
        total_active_cells: matrix.weights.len(),
    })
}

pub fn map_object_to_target_gains(
    object: &ObjectRenderMetadata,
    target_layout: SpeakerLayout,
    trims: &TrimParameters,
    height_policy: HeightFoldingPolicy,
    normalization: EnergyNormalizationMode,
) -> Result<BTreeMap<ChannelLabel, f64>, DownmixFoldingError> {
    object.validate()?;
    trims.validate()?;
    if let HeightFoldingPolicy::MidLayerBlend { ear_ratio } = height_policy {
        if !ear_ratio.is_finite() || !(0.0..=1.0).contains(&ear_ratio) {
            return Err(DownmixFoldingError::InvalidHeightBlendRatio { ratio: ear_ratio });
        }
    }

    let mut candidates: Vec<ChannelLabel> = target_layout
        .channels()
        .into_iter()
        .filter(|ch| *ch != ChannelLabel::Lfe && !object.excluded_channels.contains(ch))
        .collect();

    if candidates.is_empty() {
        return Err(DownmixFoldingError::EmptyTargetLayout);
    }

    let mut effective_z = object.position.z;
    if effective_z > POWER_EPSILON {
        match height_policy {
            HeightFoldingPolicy::DropHeight => {
                let mut empty = BTreeMap::new();
                for ch in target_layout.channels() {
                    empty.insert(ch, 0.0);
                }
                return Ok(empty);
            }
            HeightFoldingPolicy::CollapseToEar => {
                effective_z = 0.0;
                candidates.retain(|ch| ch.layer() == ChannelLayer::Ear);
            }
            HeightFoldingPolicy::MidLayerBlend { ear_ratio } => {
                effective_z *= 1.0 - ear_ratio;
                if !target_layout.has_height_channels() {
                    effective_z = 0.0;
                }
            }
            HeightFoldingPolicy::PreserveHeight => {
                if !target_layout.has_height_channels() {
                    effective_z = 0.0;
                }
            }
        }
    }

    if candidates.is_empty() {
        return Err(DownmixFoldingError::EmptyTargetLayout);
    }

    let obj_dir = ObjectPosition {
        x: object.position.x,
        y: object.position.y,
        z: effective_z,
    }
    .to_direction_vector();

    let mut raw_gains: BTreeMap<ChannelLabel, f64> = BTreeMap::new();
    if object.snap_to_speaker {
        let mut best_channel = candidates[0];
        let mut best_dot = f64::NEG_INFINITY;
        for ch in &candidates {
            let dot = obj_dir.dot(ch.direction());
            if dot > best_dot {
                best_dot = dot;
                best_channel = *ch;
            }
        }
        raw_gains.insert(best_channel, 1.0);
    } else {
        let sharpness = 1.0 + (1.0 - object.divergence) * 3.0;
        let mut sum_w = 0.0;
        for ch in &candidates {
            let cos_sim = obj_dir.dot(ch.direction()).max(0.0);
            let w = (cos_sim + object.divergence * 0.25).powf(sharpness);
            if w > POWER_EPSILON {
                raw_gains.insert(*ch, w);
                sum_w += w;
            }
        }
        if sum_w <= POWER_EPSILON {
            for ch in &candidates {
                raw_gains.insert(*ch, 1.0);
            }
        }
    }

    let height_trim = if object.position.z >= 0.75 {
        db_to_linear(trims.top_trim_db) * trims.top_polarity.sign()
    } else if object.position.z > 0.25 {
        db_to_linear(trims.height_trim_db) * trims.height_polarity.sign()
    } else {
        1.0
    };
    let object_gain = db_to_linear(object.gain_db) * object.polarity.sign() * height_trim;

    match normalization {
        EnergyNormalizationMode::ConstantPower | EnergyNormalizationMode::LoudnessWeighted => {
            let power: f64 = raw_gains.values().map(|g| g * g).sum();
            if power > POWER_EPSILON {
                let scale = 1.0 / power.sqrt();
                for g in raw_gains.values_mut() {
                    *g *= scale;
                }
            }
        }
        EnergyNormalizationMode::ConstantAmplitude => {
            let l1: f64 = raw_gains.values().map(|g| g.abs()).sum();
            if l1 > POWER_EPSILON {
                let scale = 1.0 / l1;
                for g in raw_gains.values_mut() {
                    *g *= scale;
                }
            }
        }
        EnergyNormalizationMode::None => {}
    }

    let mut result = BTreeMap::new();
    for ch in target_layout.channels() {
        let g = raw_gains.get(&ch).copied().unwrap_or(0.0) * object_gain;
        result.insert(ch, g);
    }
    Ok(result)
}

pub fn render_downmix_frame(
    config: &DownmixConfig,
    bed_frame: &BTreeMap<ChannelLabel, f64>,
    objects: &[ObjectFrameSample],
) -> Result<DownmixFrameOutput, DownmixFoldingError> {
    let matrix = build_downmix_folding_matrix(config)?;
    render_downmix_frame_with_matrix(config, &matrix, bed_frame, objects, None)
}

fn render_downmix_frame_with_matrix(
    config: &DownmixConfig,
    matrix: &DownmixFoldingMatrix,
    bed_frame: &BTreeMap<ChannelLabel, f64>,
    objects: &[ObjectFrameSample],
    lfe_filtered_override: Option<f64>,
) -> Result<DownmixFrameOutput, DownmixFoldingError> {
    let mut output_samples = BTreeMap::new();
    for ch in config.target_layout.channels() {
        output_samples.insert(ch, 0.0_f64);
    }

    let mut input_energy = 0.0_f64;
    for (channel, sample) in bed_frame {
        if !config.source_layout.contains(*channel) {
            return Err(DownmixFoldingError::UnknownSourceChannel {
                channel: *channel,
                layout: config.source_layout,
            });
        }
        if !sample.is_finite() {
            return Err(DownmixFoldingError::NonFiniteSample {
                source: format!("床轨声道 {}", channel),
            });
        }
        input_energy += sample * sample;
    }

    for cell in matrix.weights.values() {
        let raw_sample = bed_frame.get(&cell.source).copied().unwrap_or(0.0);
        let sample = if cell.source == ChannelLabel::Lfe {
            lfe_filtered_override.unwrap_or(raw_sample)
        } else {
            raw_sample
        };
        if let Some(dst) = output_samples.get_mut(&cell.target) {
            *dst += sample * cell.effective_real_projection();
        }
    }

    for obj in objects {
        if !obj.sample.is_finite() {
            return Err(DownmixFoldingError::NonFiniteSample {
                source: format!("音频对象 {}", obj.metadata.object_id),
            });
        }
        input_energy += obj.sample * obj.sample;
        let gains = map_object_to_target_gains(
            &obj.metadata,
            config.target_layout,
            &config.trims,
            config.height_policy,
            config.normalization,
        )?;
        for (target_ch, gain) in gains {
            if let Some(dst) = output_samples.get_mut(&target_ch) {
                *dst += obj.sample * gain;
            }
        }
    }

    let mut output_energy = 0.0_f64;
    let mut peak_amplitude = 0.0_f64;
    for sample in output_samples.values() {
        output_energy += sample * sample;
        let abs_val = sample.abs();
        if abs_val > peak_amplitude {
            peak_amplitude = abs_val;
        }
    }
    let energy_ratio = if input_energy > POWER_EPSILON {
        output_energy / input_energy
    } else {
        1.0
    };

    Ok(DownmixFrameOutput {
        samples: output_samples,
        input_energy,
        output_energy,
        energy_ratio,
        peak_amplitude,
    })
}

pub fn render_downmix_block(
    config: &DownmixConfig,
    bed_frames: &[BTreeMap<ChannelLabel, f64>],
    object_frames: &[Vec<ObjectFrameSample>],
    sample_rate_hz: u32,
) -> Result<DownmixBlockOutput, DownmixFoldingError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(DownmixFoldingError::InvalidSampleRate { sample_rate_hz });
    }
    if bed_frames.len() != object_frames.len() {
        return Err(DownmixFoldingError::FrameCountMismatch {
            bed_frames: bed_frames.len(),
            object_frames: object_frames.len(),
        });
    }

    let matrix = build_downmix_folding_matrix(config)?;
    let lfe_alpha = match config.lfe_policy {
        LfeRoutingPolicy::FoldToMainsWithLowPass { cutoff_hz, .. }
            if !config.target_layout.has_lfe() =>
        {
            let dt = 1.0 / f64::from(sample_rate_hz);
            let rc = 1.0 / (2.0 * PI * cutoff_hz);
            Some(dt / (rc + dt))
        }
        _ => None,
    };

    let mut lfe_state = 0.0_f64;
    let mut frames = Vec::with_capacity(bed_frames.len());
    let mut total_input_energy = 0.0_f64;
    let mut total_output_energy = 0.0_f64;
    let mut max_peak_amplitude = 0.0_f64;

    for (bed_frame, objects) in bed_frames.iter().zip(object_frames.iter()) {
        let lfe_override = if let Some(alpha) = lfe_alpha {
            let lfe_in = bed_frame.get(&ChannelLabel::Lfe).copied().unwrap_or(0.0);
            if !lfe_in.is_finite() {
                return Err(DownmixFoldingError::NonFiniteSample {
                    source: "床轨声道 LFE".to_string(),
                });
            }
            lfe_state += alpha * (lfe_in - lfe_state);
            Some(lfe_state)
        } else {
            None
        };

        let frame_out =
            render_downmix_frame_with_matrix(config, &matrix, bed_frame, objects, lfe_override)?;
        total_input_energy += frame_out.input_energy;
        total_output_energy += frame_out.output_energy;
        if frame_out.peak_amplitude > max_peak_amplitude {
            max_peak_amplitude = frame_out.peak_amplitude;
        }
        frames.push(frame_out);
    }

    let block_energy_ratio = if total_input_energy > POWER_EPSILON {
        total_output_energy / total_input_energy
    } else {
        1.0
    };

    Ok(DownmixBlockOutput {
        frames,
        total_input_energy,
        total_output_energy,
        block_energy_ratio,
        max_peak_amplitude,
    })
}

#[cfg(test)]
mod tests;
