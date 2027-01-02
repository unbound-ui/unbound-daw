use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const EPS_DEFAULT_DET: f64 = 1e-4;
const EPS_DEFAULT_ANGLE_RAD: f64 = 1e-4;
const EPS_DEFAULT_GAIN: f64 = 1e-9;
const EPS_COPLANAR: f64 = 1e-7;
const EPS_VECTOR_ZERO: f64 = 1e-12;
const FULL_SPHERE_SR: f64 = 4.0 * PI;
const MIN_OPEN_DOME_COVERAGE_SR: f64 = 11.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VbapMode {
    Mode2d,
    Mode3d,
}

impl fmt::Display for VbapMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mode2d => f.write_str("二维平面"),
            Self::Mode3d => f.write_str("三维球面"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn try_normalize(self) -> Result<Self, VbapError> {
        if !self.is_finite() {
            return Err(VbapError::NonFiniteParameter {
                field: "方向向量".to_string(),
            });
        }
        let len = self.norm();
        if !len.is_finite() || len <= EPS_VECTOR_ZERO {
            return Err(VbapError::ZeroLengthVector);
        }
        Ok(self.scale(1.0 / len))
    }

    pub fn from_azimuth_elevation_deg(
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() {
            return Err(VbapError::NonFiniteParameter {
                field: "方位角".to_string(),
            });
        }
        if !elevation_deg.is_finite() {
            return Err(VbapError::NonFiniteParameter {
                field: "俯仰角".to_string(),
            });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(VbapError::ElevationOutOfRange {
                value: elevation_deg,
            });
        }
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        Self::new(cos_el * az.sin(), cos_el * az.cos(), el.sin()).try_normalize()
    }

    pub fn azimuth_deg(self) -> f64 {
        self.x.atan2(self.y).to_degrees()
    }

    pub fn elevation_deg(self) -> f64 {
        let horizontal = (self.x * self.x + self.y * self.y).sqrt();
        self.z.atan2(horizontal).to_degrees()
    }

    pub fn angle_rad(self, other: Self) -> f64 {
        let dot = self.dot(other).clamp(-1.0, 1.0);
        dot.acos()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSpec {
    pub id: String,
    pub channel_index: usize,
    pub direction: Vec3,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub is_lfe: bool,
    pub gain_trim_db: f64,
}

impl SpeakerSpec {
    pub fn from_angles(
        id: impl Into<String>,
        channel_index: usize,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapError> {
        let speaker_id = id.into();
        if speaker_id.trim().is_empty() {
            return Err(VbapError::InvalidSpeakerId);
        }
        let direction = Vec3::from_azimuth_elevation_deg(azimuth_deg, elevation_deg)?;
        Ok(Self {
            id: speaker_id,
            channel_index,
            direction,
            azimuth_deg,
            elevation_deg,
            is_lfe: false,
            gain_trim_db: 0.0,
        })
    }

    pub fn lfe(id: impl Into<String>, channel_index: usize) -> Result<Self, VbapError> {
        let speaker_id = id.into();
        if speaker_id.trim().is_empty() {
            return Err(VbapError::InvalidSpeakerId);
        }
        Ok(Self {
            id: speaker_id,
            channel_index,
            direction: Vec3::new(0.0, 1.0, 0.0),
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            is_lfe: true,
            gain_trim_db: 0.0,
        })
    }

    pub fn with_gain_trim_db(mut self, gain_trim_db: f64) -> Result<Self, VbapError> {
        if !gain_trim_db.is_finite() {
            return Err(VbapError::NonFiniteParameter {
                field: "扬声器增益微调".to_string(),
            });
        }
        self.gain_trim_db = gain_trim_db;
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizationMode {
    Energy,
    Amplitude,
    Custom { exponent: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapConfig {
    pub mode: VbapMode,
    pub normalization: NormalizationMode,
    pub min_determinant: f64,
    pub duplicate_angle_eps_rad: f64,
    pub gain_eps: f64,
    pub max_pair_angle_deg: f64,
    pub max_triplet_aperture_deg: f64,
    pub spread_deg: f64,
    pub spread_samples: usize,
    pub apply_speaker_trim: bool,
}

impl Default for VbapConfig {
    fn default() -> Self {
        Self {
            mode: VbapMode::Mode3d,
            normalization: NormalizationMode::Energy,
            min_determinant: EPS_DEFAULT_DET,
            duplicate_angle_eps_rad: EPS_DEFAULT_ANGLE_RAD,
            gain_eps: EPS_DEFAULT_GAIN,
            max_pair_angle_deg: 180.0,
            max_triplet_aperture_deg: 179.0,
            spread_deg: 0.0,
            spread_samples: 8,
            apply_speaker_trim: false,
        }
    }
}

impl VbapConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.min_determinant.is_finite() || self.min_determinant <= 0.0 {
            return Err(VbapError::InvalidTolerance {
                field: "最小行列式阈值".to_string(),
                value: self.min_determinant,
            });
        }
        if !self.duplicate_angle_eps_rad.is_finite() || self.duplicate_angle_eps_rad <= 0.0 {
            return Err(VbapError::InvalidTolerance {
                field: "重复方向角容差".to_string(),
                value: self.duplicate_angle_eps_rad,
            });
        }
        if !self.gain_eps.is_finite() || self.gain_eps < 0.0 {
            return Err(VbapError::InvalidTolerance {
                field: "增益容差".to_string(),
                value: self.gain_eps,
            });
        }
        if !self.max_pair_angle_deg.is_finite()
            || self.max_pair_angle_deg <= 0.0
            || self.max_pair_angle_deg > 360.0
        {
            return Err(VbapError::InvalidTolerance {
                field: "二维最大配对夹角".to_string(),
                value: self.max_pair_angle_deg,
            });
        }
        if !self.max_triplet_aperture_deg.is_finite()
            || self.max_triplet_aperture_deg <= 0.0
            || self.max_triplet_aperture_deg > 180.0
        {
            return Err(VbapError::InvalidTolerance {
                field: "三维最大三角张角".to_string(),
                value: self.max_triplet_aperture_deg,
            });
        }
        if !self.spread_deg.is_finite() || !(0.0..=180.0).contains(&self.spread_deg) {
            return Err(VbapError::InvalidSpreadAngle {
                value: self.spread_deg,
            });
        }
        if let NormalizationMode::Custom { exponent } = self.normalization
            && (!exponent.is_finite() || exponent <= 0.0)
        {
            return Err(VbapError::InvalidNormalizationExponent { value: exponent });
        }
        if self.spread_deg > 0.0 && self.spread_samples == 0 {
            return Err(VbapError::InvalidTolerance {
                field: "扩散采样点数".to_string(),
                value: 0.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VbapError {
    InvalidSpeakerId,
    DuplicateSpeakerId {
        id: String,
    },
    DuplicateChannelIndex {
        index: usize,
    },
    ElevationOutOfRange {
        value: f64,
    },
    InsufficientSpeakers {
        mode: VbapMode,
        required: usize,
        actual: usize,
    },
    NonFiniteParameter {
        field: String,
    },
    ZeroLengthVector,
    DuplicateSpeakerDirection {
        first_id: String,
        second_id: String,
    },
    InvalidNormalizationExponent {
        value: f64,
    },
    InvalidSpreadAngle {
        value: f64,
    },
    InvalidTolerance {
        field: String,
        value: f64,
    },
    MeshBuildFailed {
        reason: String,
    },
    EmptyMesh,
    InvalidGainResult,
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpeakerId => f.write_str("扬声器标识不能为空"),
            Self::DuplicateSpeakerId { id } => write!(f, "存在重复的扬声器标识：{id}"),
            Self::DuplicateChannelIndex { index } => write!(f, "存在重复的声道索引：{index}"),
            Self::ElevationOutOfRange { value } => {
                write!(f, "俯仰角超出有效范围 [-90, 90]：{value}")
            }
            Self::InsufficientSpeakers {
                mode,
                required,
                actual,
            } => write!(
                f,
                "{mode} 模式至少需要 {required} 只有效扬声器，实际仅有 {actual} 只"
            ),
            Self::NonFiniteParameter { field } => write!(f, "参数不是有限数值：{field}"),
            Self::ZeroLengthVector => f.write_str("方向向量长度过小，无法归一化"),
            Self::DuplicateSpeakerDirection {
                first_id,
                second_id,
            } => write!(f, "扬声器方向重合或过近：{first_id} 与 {second_id}"),
            Self::InvalidNormalizationExponent { value } => {
                write!(f, "归一化指数必须为正有限数：{value}")
            }
            Self::InvalidSpreadAngle { value } => {
                write!(f, "扩散角必须在 [0, 180] 度范围内：{value}")
            }
            Self::InvalidTolerance { field, value } => {
                write!(f, "参数 {field} 的数值无效：{value}")
            }
            Self::MeshBuildFailed { reason } => write!(f, "扬声器网格构建失败：{reason}"),
            Self::EmptyMesh => f.write_str("扬声器网格中没有可用基底"),
            Self::InvalidGainResult => f.write_str("计算得到的扬声器增益向量无效"),
        }
    }
}

impl std::error::Error for VbapError {}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPair2d {
    pub speakers: [usize; 2],
    pub inv_matrix: [[f64; 2]; 2],
    pub determinant: f64,
    pub span_angle_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerTriplet3d {
    pub speakers: [usize; 3],
    pub inv_matrix: [[f64; 3]; 3],
    pub determinant: f64,
    pub solid_angle_sr: f64,
    pub centroid: Vec3,
    pub min_edge_angle_deg: f64,
    pub max_edge_angle_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerGain {
    pub speaker_index: usize,
    pub channel_index: usize,
    pub id: String,
    pub linear_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapPanResult {
    pub mode: VbapMode,
    pub direction: Vec3,
    pub active_basis_index: usize,
    pub gains: Vec<SpeakerGain>,
    pub gain_by_channel: BTreeMap<usize, f64>,
    pub raw_norm: f64,
    pub normalized_energy: f64,
    pub normalized_amplitude: f64,
    pub used_fallback: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapMeshDiagnostics {
    pub mode: VbapMode,
    pub total_speaker_count: usize,
    pub active_speaker_count: usize,
    pub lfe_speaker_count: usize,
    pub basis_count: usize,
    pub total_solid_angle_sr: f64,
    pub min_determinant: f64,
    pub max_determinant: f64,
    pub max_gap_angle_deg: f64,
    pub is_closed_hull: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VbapLayoutPreset {
    Stereo,
    Quad,
    Surround51,
    Surround71,
    Atmos514,
    Atmos714,
    Octahedron,
}

impl VbapLayoutPreset {
    pub fn build_speakers(self) -> Result<Vec<SpeakerSpec>, VbapError> {
        match self {
            Self::Stereo => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
            ]),
            Self::Quad => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -45.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 45.0, 0.0)?,
                SpeakerSpec::from_angles("Ls", 2, -135.0, 0.0)?,
                SpeakerSpec::from_angles("Rs", 3, 135.0, 0.0)?,
            ]),
            Self::Surround51 => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
                SpeakerSpec::from_angles("C", 2, 0.0, 0.0)?,
                SpeakerSpec::lfe("LFE", 3)?,
                SpeakerSpec::from_angles("Ls", 4, -110.0, 0.0)?,
                SpeakerSpec::from_angles("Rs", 5, 110.0, 0.0)?,
            ]),
            Self::Surround71 => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
                SpeakerSpec::from_angles("C", 2, 0.0, 0.0)?,
                SpeakerSpec::lfe("LFE", 3)?,
                SpeakerSpec::from_angles("Lss", 4, -90.0, 0.0)?,
                SpeakerSpec::from_angles("Rss", 5, 90.0, 0.0)?,
                SpeakerSpec::from_angles("Lrs", 6, -135.0, 0.0)?,
                SpeakerSpec::from_angles("Rrs", 7, 135.0, 0.0)?,
            ]),
            Self::Atmos514 => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
                SpeakerSpec::from_angles("C", 2, 0.0, 0.0)?,
                SpeakerSpec::lfe("LFE", 3)?,
                SpeakerSpec::from_angles("Ls", 4, -110.0, 0.0)?,
                SpeakerSpec::from_angles("Rs", 5, 110.0, 0.0)?,
                SpeakerSpec::from_angles("Ltf", 6, -45.0, 45.0)?,
                SpeakerSpec::from_angles("Rtf", 7, 45.0, 45.0)?,
                SpeakerSpec::from_angles("Ltr", 8, -135.0, 45.0)?,
                SpeakerSpec::from_angles("Rtr", 9, 135.0, 45.0)?,
            ]),
            Self::Atmos714 => Ok(vec![
                SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
                SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
                SpeakerSpec::from_angles("C", 2, 0.0, 0.0)?,
                SpeakerSpec::lfe("LFE", 3)?,
                SpeakerSpec::from_angles("Lss", 4, -90.0, 0.0)?,
                SpeakerSpec::from_angles("Rss", 5, 90.0, 0.0)?,
                SpeakerSpec::from_angles("Lrs", 6, -135.0, 0.0)?,
                SpeakerSpec::from_angles("Rrs", 7, 135.0, 0.0)?,
                SpeakerSpec::from_angles("Ltf", 8, -45.0, 45.0)?,
                SpeakerSpec::from_angles("Rtf", 9, 45.0, 45.0)?,
                SpeakerSpec::from_angles("Ltr", 10, -135.0, 45.0)?,
                SpeakerSpec::from_angles("Rtr", 11, 135.0, 45.0)?,
            ]),
            Self::Octahedron => Ok(vec![
                SpeakerSpec::from_angles("Front", 0, 0.0, 0.0)?,
                SpeakerSpec::from_angles("Right", 1, 90.0, 0.0)?,
                SpeakerSpec::from_angles("Back", 2, 180.0, 0.0)?,
                SpeakerSpec::from_angles("Left", 3, -90.0, 0.0)?,
                SpeakerSpec::from_angles("Top", 4, 0.0, 90.0)?,
                SpeakerSpec::from_angles("Bottom", 5, 0.0, -90.0)?,
            ]),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapMesh {
    config: VbapConfig,
    all_speaker_count: usize,
    lfe_speaker_count: usize,
    active_speakers: Vec<SpeakerSpec>,
    pairs_2d: Vec<SpeakerPair2d>,
    triplets_3d: Vec<SpeakerTriplet3d>,
}

impl VbapMesh {
    pub fn build(speakers: &[SpeakerSpec], config: VbapConfig) -> Result<Self, VbapError> {
        config.validate()?;
        let mut seen_ids = BTreeSet::new();
        let mut seen_channels = BTreeSet::new();
        let mut active_speakers = Vec::new();
        let mut lfe_speaker_count = 0usize;

        for spk in speakers {
            if spk.id.trim().is_empty() {
                return Err(VbapError::InvalidSpeakerId);
            }
            if !seen_ids.insert(spk.id.clone()) {
                return Err(VbapError::DuplicateSpeakerId { id: spk.id.clone() });
            }
            if !seen_channels.insert(spk.channel_index) {
                return Err(VbapError::DuplicateChannelIndex {
                    index: spk.channel_index,
                });
            }
            if !spk.gain_trim_db.is_finite() {
                return Err(VbapError::NonFiniteParameter {
                    field: "扬声器增益微调".to_string(),
                });
            }
            if spk.is_lfe {
                lfe_speaker_count += 1;
                continue;
            }
            let dir = spk.direction.try_normalize()?;
            let mut normalized_spk = spk.clone();
            normalized_spk.direction = dir;
            active_speakers.push(normalized_spk);
        }

        let required = match config.mode {
            VbapMode::Mode2d => 2,
            VbapMode::Mode3d => 3,
        };
        if active_speakers.len() < required {
            return Err(VbapError::InsufficientSpeakers {
                mode: config.mode,
                required,
                actual: active_speakers.len(),
            });
        }

        validate_unique_directions(
            &active_speakers,
            config.mode,
            config.duplicate_angle_eps_rad,
        )?;

        let (pairs_2d, triplets_3d) = match config.mode {
            VbapMode::Mode2d => {
                let pairs = build_pairs_2d(&active_speakers, &config)?;
                if pairs.is_empty() {
                    return Err(VbapError::MeshBuildFailed {
                        reason: "无法构建有效的二维扬声器配对".to_string(),
                    });
                }
                (pairs, Vec::new())
            }
            VbapMode::Mode3d => {
                let triplets = build_triplets_3d(&active_speakers, &config)?;
                if triplets.is_empty() {
                    return Err(VbapError::MeshBuildFailed {
                        reason: "无法构建有效的三维扬声器三元组".to_string(),
                    });
                }
                (Vec::new(), triplets)
            }
        };

        Ok(Self {
            config,
            all_speaker_count: speakers.len(),
            lfe_speaker_count,
            active_speakers,
            pairs_2d,
            triplets_3d,
        })
    }

    pub fn config(&self) -> &VbapConfig {
        &self.config
    }

    pub fn active_speakers(&self) -> &[SpeakerSpec] {
        &self.active_speakers
    }

    pub fn pairs_2d(&self) -> &[SpeakerPair2d] {
        &self.pairs_2d
    }

    pub fn triplets_3d(&self) -> &[SpeakerTriplet3d] {
        &self.triplets_3d
    }

    pub fn diagnostics(&self) -> VbapMeshDiagnostics {
        match self.config.mode {
            VbapMode::Mode2d => {
                let mut min_det = f64::INFINITY;
                let mut max_det = 0.0_f64;
                let mut max_gap = 0.0_f64;
                for pair in &self.pairs_2d {
                    let abs_det = pair.determinant.abs();
                    if abs_det < min_det {
                        min_det = abs_det;
                    }
                    if abs_det > max_det {
                        max_det = abs_det;
                    }
                    if pair.span_angle_deg > max_gap {
                        max_gap = pair.span_angle_deg;
                    }
                }
                if !min_det.is_finite() {
                    min_det = 0.0;
                }
                VbapMeshDiagnostics {
                    mode: VbapMode::Mode2d,
                    total_speaker_count: self.all_speaker_count,
                    active_speaker_count: self.active_speakers.len(),
                    lfe_speaker_count: self.lfe_speaker_count,
                    basis_count: self.pairs_2d.len(),
                    total_solid_angle_sr: 0.0,
                    min_determinant: min_det,
                    max_determinant: max_det,
                    max_gap_angle_deg: max_gap,
                    is_closed_hull: max_gap <= self.config.max_pair_angle_deg,
                }
            }
            VbapMode::Mode3d => {
                let mut min_det = f64::INFINITY;
                let mut max_det = 0.0_f64;
                let mut total_sr = 0.0_f64;
                let mut max_edge = 0.0_f64;
                for triplet in &self.triplets_3d {
                    let abs_det = triplet.determinant.abs();
                    if abs_det < min_det {
                        min_det = abs_det;
                    }
                    if abs_det > max_det {
                        max_det = abs_det;
                    }
                    total_sr += triplet.solid_angle_sr;
                    if triplet.max_edge_angle_deg > max_edge {
                        max_edge = triplet.max_edge_angle_deg;
                    }
                }
                if !min_det.is_finite() {
                    min_det = 0.0;
                }
                VbapMeshDiagnostics {
                    mode: VbapMode::Mode3d,
                    total_speaker_count: self.all_speaker_count,
                    active_speaker_count: self.active_speakers.len(),
                    lfe_speaker_count: self.lfe_speaker_count,
                    basis_count: self.triplets_3d.len(),
                    total_solid_angle_sr: total_sr,
                    min_determinant: min_det,
                    max_determinant: max_det,
                    max_gap_angle_deg: max_edge,
                    is_closed_hull: total_sr >= MIN_OPEN_DOME_COVERAGE_SR,
                }
            }
        }
    }

    pub fn summary_map(&self) -> BTreeMap<String, String> {
        let diag = self.diagnostics();
        let mut map = BTreeMap::new();
        map.insert("模式".to_string(), diag.mode.to_string());
        map.insert(
            "总扬声器数".to_string(),
            diag.total_speaker_count.to_string(),
        );
        map.insert(
            "有效扬声器数".to_string(),
            diag.active_speaker_count.to_string(),
        );
        map.insert(
            "低频效果声道数".to_string(),
            diag.lfe_speaker_count.to_string(),
        );
        map.insert("基底数量".to_string(), diag.basis_count.to_string());
        map.insert(
            "总立体角".to_string(),
            format!("{:.6}", diag.total_solid_angle_sr),
        );
        map.insert(
            "最小行列式".to_string(),
            format!("{:.6}", diag.min_determinant),
        );
        map.insert(
            "最大张角".to_string(),
            format!("{:.4}", diag.max_gap_angle_deg),
        );
        map.insert(
            "覆盖闭合".to_string(),
            if diag.is_closed_hull { "是" } else { "否" }.to_string(),
        );
        map
    }

    pub fn pan_angles(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<VbapPanResult, VbapError> {
        let dir = Vec3::from_azimuth_elevation_deg(azimuth_deg, elevation_deg)?;
        self.pan_direction(dir)
    }

    pub fn pan_direction(&self, direction: Vec3) -> Result<VbapPanResult, VbapError> {
        let unit_dir = direction.try_normalize()?;
        if self.config.spread_deg > 0.0 {
            return self.pan_with_spread(unit_dir);
        }
        self.pan_single_direction(unit_dir)
    }

    pub fn full_gain_vector(&self, result: &VbapPanResult) -> Vec<f64> {
        let mut vec = vec![0.0_f64; self.active_speakers.len()];
        for gain in &result.gains {
            if let Some(slot) = vec.get_mut(gain.speaker_index) {
                *slot = gain.linear_gain;
            }
        }
        vec
    }

    fn pan_single_direction(&self, unit_dir: Vec3) -> Result<VbapPanResult, VbapError> {
        match self.config.mode {
            VbapMode::Mode2d => self.pan_single_2d(unit_dir),
            VbapMode::Mode3d => self.pan_single_3d(unit_dir),
        }
    }

    fn pan_single_2d(&self, unit_dir: Vec3) -> Result<VbapPanResult, VbapError> {
        if self.pairs_2d.is_empty() {
            return Err(VbapError::EmptyMesh);
        }
        let xy = project_xy_unit(unit_dir)?;
        let mut best_enclosing: Option<(usize, [f64; 2], f64)> = None;
        let mut best_fallback: Option<(usize, [f64; 2], f64)> = None;

        for (idx, pair) in self.pairs_2d.iter().enumerate() {
            let g0 = pair.inv_matrix[0][0] * xy[0] + pair.inv_matrix[0][1] * xy[1];
            let g1 = pair.inv_matrix[1][0] * xy[0] + pair.inv_matrix[1][1] * xy[1];
            if !g0.is_finite() || !g1.is_finite() {
                continue;
            }
            let min_g = g0.min(g1);
            if min_g >= -self.config.gain_eps {
                let c0 = g0.max(0.0);
                let c1 = g1.max(0.0);
                if c0 + c1 > EPS_VECTOR_ZERO
                    && best_enclosing
                        .map(|(_, _, best_min)| min_g > best_min)
                        .unwrap_or(true)
                {
                    best_enclosing = Some((idx, [c0, c1], min_g));
                }
            }
            if best_fallback
                .map(|(_, _, best_min)| min_g > best_min)
                .unwrap_or(true)
            {
                best_fallback = Some((idx, [g0.max(0.0), g1.max(0.0)], min_g));
            }
        }

        let (basis_idx, raw_gains, used_fallback) = match best_enclosing {
            Some((idx, g, _)) => (idx, g, false),
            None => match best_fallback {
                Some((idx, g, _)) => (idx, g, true),
                None => return Err(VbapError::InvalidGainResult),
            },
        };

        let pair = &self.pairs_2d[basis_idx];
        let mut entries = vec![
            (pair.speakers[0], raw_gains[0]),
            (pair.speakers[1], raw_gains[1]),
        ];
        if entries.iter().all(|(_, v)| *v <= EPS_VECTOR_ZERO) {
            let nearest = nearest_speaker_index(&self.active_speakers, unit_dir, VbapMode::Mode2d)?;
            entries = vec![(nearest, 1.0)];
        }
        self.finalize_result(unit_dir, basis_idx, entries, used_fallback)
    }

    fn pan_single_3d(&self, unit_dir: Vec3) -> Result<VbapPanResult, VbapError> {
        if self.triplets_3d.is_empty() {
            return Err(VbapError::EmptyMesh);
        }
        let mut best_enclosing: Option<(usize, [f64; 3], f64)> = None;
        let mut best_fallback: Option<(usize, [f64; 3], f64)> = None;

        for (idx, triplet) in self.triplets_3d.iter().enumerate() {
            let g0 = triplet.inv_matrix[0][0] * unit_dir.x
                + triplet.inv_matrix[0][1] * unit_dir.y
                + triplet.inv_matrix[0][2] * unit_dir.z;
            let g1 = triplet.inv_matrix[1][0] * unit_dir.x
                + triplet.inv_matrix[1][1] * unit_dir.y
                + triplet.inv_matrix[1][2] * unit_dir.z;
            let g2 = triplet.inv_matrix[2][0] * unit_dir.x
                + triplet.inv_matrix[2][1] * unit_dir.y
                + triplet.inv_matrix[2][2] * unit_dir.z;
            if !g0.is_finite() || !g1.is_finite() || !g2.is_finite() {
                continue;
            }
            let min_g = g0.min(g1).min(g2);
            if min_g >= -self.config.gain_eps {
                let c0 = g0.max(0.0);
                let c1 = g1.max(0.0);
                let c2 = g2.max(0.0);
                if c0 + c1 + c2 > EPS_VECTOR_ZERO
                    && best_enclosing
                        .map(|(_, _, best_min)| min_g > best_min)
                        .unwrap_or(true)
                {
                    best_enclosing = Some((idx, [c0, c1, c2], min_g));
                }
            }
            if best_fallback
                .map(|(_, _, best_min)| min_g > best_min)
                .unwrap_or(true)
            {
                best_fallback = Some((idx, [g0.max(0.0), g1.max(0.0), g2.max(0.0)], min_g));
            }
        }

        let (basis_idx, raw_gains, used_fallback) = match best_enclosing {
            Some((idx, g, _)) => (idx, g, false),
            None => match best_fallback {
                Some((idx, g, _)) => (idx, g, true),
                None => return Err(VbapError::InvalidGainResult),
            },
        };

        let triplet = &self.triplets_3d[basis_idx];
        let mut entries = vec![
            (triplet.speakers[0], raw_gains[0]),
            (triplet.speakers[1], raw_gains[1]),
            (triplet.speakers[2], raw_gains[2]),
        ];
        if entries.iter().all(|(_, v)| *v <= EPS_VECTOR_ZERO) {
            let nearest = nearest_speaker_index(&self.active_speakers, unit_dir, VbapMode::Mode3d)?;
            entries = vec![(nearest, 1.0)];
        }
        self.finalize_result(unit_dir, basis_idx, entries, used_fallback)
    }

    fn pan_with_spread(&self, center_dir: Vec3) -> Result<VbapPanResult, VbapError> {
        let mut accumulated: BTreeMap<usize, f64> = BTreeMap::new();
        let center_result = self.pan_single_direction(center_dir)?;
        let mut used_fallback = center_result.used_fallback;
        for gain in &center_result.gains {
            *accumulated.entry(gain.speaker_index).or_insert(0.0) += gain.linear_gain;
        }

        let half_rad = (self.config.spread_deg * 0.5).to_radians();
        let count = self.config.spread_samples;
        match self.config.mode {
            VbapMode::Mode2d => {
                let base_az = center_dir.azimuth_deg().to_radians();
                for offset_idx in 0..count {
                    let frac = (offset_idx + 1) as f64 / count as f64;
                    let delta = half_rad * frac;
                    for sign in [-1.0_f64, 1.0_f64] {
                        let az = base_az + sign * delta;
                        let sample_dir = Vec3::new(az.sin(), az.cos(), 0.0).try_normalize()?;
                        let res = self.pan_single_2d(sample_dir)?;
                        used_fallback |= res.used_fallback;
                        for gain in &res.gains {
                            *accumulated.entry(gain.speaker_index).or_insert(0.0) +=
                                gain.linear_gain;
                        }
                    }
                }
            }
            VbapMode::Mode3d => {
                let (tangent_u, tangent_v) = orthonormal_basis(center_dir);
                let sin_r = half_rad.sin();
                let cos_r = half_rad.cos();
                for idx in 0..count {
                    let theta = 2.0 * PI * (idx as f64) / (count as f64);
                    let ring_dir = center_dir
                        .scale(cos_r)
                        .add(tangent_u.scale(sin_r * theta.cos()))
                        .add(tangent_v.scale(sin_r * theta.sin()))
                        .try_normalize()?;
                    let res = self.pan_single_3d(ring_dir)?;
                    used_fallback |= res.used_fallback;
                    for gain in &res.gains {
                        *accumulated.entry(gain.speaker_index).or_insert(0.0) += gain.linear_gain;
                    }
                }
            }
        }

        let entries: Vec<(usize, f64)> = accumulated.into_iter().collect();
        self.finalize_result(
            center_dir,
            center_result.active_basis_index,
            entries,
            used_fallback,
        )
    }

    fn finalize_result(
        &self,
        direction: Vec3,
        active_basis_index: usize,
        entries: Vec<(usize, f64)>,
        used_fallback: bool,
    ) -> Result<VbapPanResult, VbapError> {
        let mut combined: BTreeMap<usize, f64> = BTreeMap::new();
        for (spk_idx, value) in entries {
            if !value.is_finite() {
                return Err(VbapError::InvalidGainResult);
            }
            let clamped = value.max(0.0);
            if clamped > 0.0 {
                *combined.entry(spk_idx).or_insert(0.0) += clamped;
            }
        }
        if combined.is_empty() {
            return Err(VbapError::InvalidGainResult);
        }

        let values: Vec<f64> = combined.values().copied().collect();
        let raw_norm = compute_norm(&values, self.config.normalization)?;
        if !raw_norm.is_finite() || raw_norm <= EPS_VECTOR_ZERO {
            return Err(VbapError::InvalidGainResult);
        }

        let mut gains = Vec::with_capacity(combined.len());
        let mut gain_by_channel = BTreeMap::new();
        let mut energy = 0.0_f64;
        let mut amplitude = 0.0_f64;

        for (spk_idx, raw_value) in combined {
            let spk = &self.active_speakers[spk_idx];
            let mut normalized = raw_value / raw_norm;
            if self.config.apply_speaker_trim {
                let trim = 10.0_f64.powf(spk.gain_trim_db / 20.0);
                if !trim.is_finite() {
                    return Err(VbapError::InvalidGainResult);
                }
                normalized *= trim;
            }
            if normalized <= self.config.gain_eps {
                continue;
            }
            energy += normalized * normalized;
            amplitude += normalized.abs();
            gain_by_channel.insert(spk.channel_index, normalized);
            gains.push(SpeakerGain {
                speaker_index: spk_idx,
                channel_index: spk.channel_index,
                id: spk.id.clone(),
                linear_gain: normalized,
            });
        }

        if gains.is_empty() {
            return Err(VbapError::InvalidGainResult);
        }
        gains.sort_by_key(|g| g.channel_index);

        Ok(VbapPanResult {
            mode: self.config.mode,
            direction,
            active_basis_index,
            gains,
            gain_by_channel,
            raw_norm,
            normalized_energy: energy,
            normalized_amplitude: amplitude,
            used_fallback,
        })
    }
}

fn project_xy_unit(vec: Vec3) -> Result<[f64; 2], VbapError> {
    let len = (vec.x * vec.x + vec.y * vec.y).sqrt();
    if !len.is_finite() || len <= EPS_VECTOR_ZERO {
        return Err(VbapError::ZeroLengthVector);
    }
    Ok([vec.x / len, vec.y / len])
}

fn validate_unique_directions(
    speakers: &[SpeakerSpec],
    mode: VbapMode,
    eps_rad: f64,
) -> Result<(), VbapError> {
    for i in 0..speakers.len() {
        for j in (i + 1)..speakers.len() {
            let angle = match mode {
                VbapMode::Mode2d => {
                    let a = project_xy_unit(speakers[i].direction)?;
                    let b = project_xy_unit(speakers[j].direction)?;
                    let dot = (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0);
                    dot.acos()
                }
                VbapMode::Mode3d => speakers[i].direction.angle_rad(speakers[j].direction),
            };
            if angle < eps_rad {
                return Err(VbapError::DuplicateSpeakerDirection {
                    first_id: speakers[i].id.clone(),
                    second_id: speakers[j].id.clone(),
                });
            }
        }
    }
    Ok(())
}

fn build_pairs_2d(
    speakers: &[SpeakerSpec],
    config: &VbapConfig,
) -> Result<Vec<SpeakerPair2d>, VbapError> {
    let mut ordered: Vec<(usize, f64, [f64; 2])> = Vec::with_capacity(speakers.len());
    for (idx, spk) in speakers.iter().enumerate() {
        let xy = project_xy_unit(spk.direction)?;
        let mut az = xy[0].atan2(xy[1]);
        if az < 0.0 {
            az += 2.0 * PI;
        }
        ordered.push((idx, az, xy));
    }
    ordered.sort_by(|a, b| a.1.total_cmp(&b.1));

    let count = ordered.len();
    let mut pairs = Vec::with_capacity(count);
    for pos in 0..count {
        let next = (pos + 1) % count;
        let (i0, az0, v0) = ordered[pos];
        let (i1, az1, v1) = ordered[next];
        if i0 == i1 {
            continue;
        }
        let mut span_rad = az1 - az0;
        if span_rad <= 0.0 {
            span_rad += 2.0 * PI;
        }
        let det = v0[0] * v1[1] - v1[0] * v0[1];
        if !det.is_finite() || det.abs() < config.min_determinant {
            continue;
        }
        let inv_det = 1.0 / det;
        let inv_matrix = [
            [v1[1] * inv_det, -v1[0] * inv_det],
            [-v0[1] * inv_det, v0[0] * inv_det],
        ];
        pairs.push(SpeakerPair2d {
            speakers: [i0, i1],
            inv_matrix,
            determinant: det,
            span_angle_deg: span_rad.to_degrees(),
        });
    }
    Ok(pairs)
}

fn build_triplets_3d(
    speakers: &[SpeakerSpec],
    config: &VbapConfig,
) -> Result<Vec<SpeakerTriplet3d>, VbapError> {
    let n = speakers.len();
    let mut seen_facets: BTreeSet<Vec<usize>> = BTreeSet::new();
    let mut seen_triplets: BTreeSet<[usize; 3]> = BTreeSet::new();
    let mut triplets = Vec::new();

    for i in 0..n {
        let p0 = speakers[i].direction;
        for j in (i + 1)..n {
            let p1 = speakers[j].direction;
            for k in (j + 1)..n {
                let p2 = speakers[k].direction;
                let normal_raw = p1.sub(p0).cross(p2.sub(p0));
                let normal_len = normal_raw.norm();
                if !normal_len.is_finite() || normal_len <= EPS_VECTOR_ZERO {
                    continue;
                }
                let mut normal = normal_raw.scale(1.0 / normal_len);
                if normal.dot(p0) < 0.0 {
                    normal = normal.scale(-1.0);
                }

                let plane_dist = normal.dot(p0);
                if plane_dist <= EPS_COPLANAR {
                    continue;
                }

                let mut all_behind_or_on = true;
                let mut coplanar_indices = Vec::new();
                for (m, spk) in speakers.iter().enumerate() {
                    let signed = normal.dot(spk.direction) - plane_dist;
                    if signed > EPS_COPLANAR {
                        all_behind_or_on = false;
                        break;
                    }
                    if signed.abs() <= EPS_COPLANAR {
                        coplanar_indices.push(m);
                    }
                }
                if !all_behind_or_on || coplanar_indices.len() < 3 {
                    continue;
                }

                coplanar_indices.sort_unstable();
                if !seen_facets.insert(coplanar_indices.clone()) {
                    continue;
                }

                let ordered_ring = sort_coplanar_ccw(&coplanar_indices, speakers, normal);
                let anchor = ordered_ring[0];
                for pos in 1..(ordered_ring.len() - 1) {
                    let b = ordered_ring[pos];
                    let c = ordered_ring[pos + 1];
                    let mut key = [anchor, b, c];
                    key.sort_unstable();
                    if !seen_triplets.insert(key) {
                        continue;
                    }
                    if let Some(triplet) = make_triplet_3d(anchor, b, c, speakers, config)? {
                        triplets.push(triplet);
                    }
                }
            }
        }
    }

    Ok(triplets)
}

fn sort_coplanar_ccw(indices: &[usize], speakers: &[SpeakerSpec], normal: Vec3) -> Vec<usize> {
    let mut centroid = Vec3::new(0.0, 0.0, 0.0);
    for &idx in indices {
        centroid = centroid.add(speakers[idx].direction);
    }
    centroid = centroid.scale(1.0 / (indices.len() as f64));
    let (u, v) = orthonormal_basis(normal);
    let mut keyed: Vec<(usize, f64)> = indices
        .iter()
        .map(|&idx| {
            let offset = speakers[idx].direction.sub(centroid);
            let angle = offset.dot(v).atan2(offset.dot(u));
            (idx, angle)
        })
        .collect();
    keyed.sort_by(|a, b| a.1.total_cmp(&b.1));
    keyed.into_iter().map(|(idx, _)| idx).collect()
}

fn make_triplet_3d(
    i0: usize,
    i1: usize,
    i2: usize,
    speakers: &[SpeakerSpec],
    config: &VbapConfig,
) -> Result<Option<SpeakerTriplet3d>, VbapError> {
    let a = speakers[i0].direction;
    let b = speakers[i1].direction;
    let c = speakers[i2].direction;

    let ab = a.angle_rad(b).to_degrees();
    let bc = b.angle_rad(c).to_degrees();
    let ca = c.angle_rad(a).to_degrees();
    let min_edge = ab.min(bc).min(ca);
    let max_edge = ab.max(bc).max(ca);
    if max_edge > config.max_triplet_aperture_deg {
        return Ok(None);
    }

    let (idx1, idx2, v1, v2, det) = {
        let raw_det = a.dot(b.cross(c));
        if raw_det < 0.0 {
            (i2, i1, c, b, -raw_det)
        } else {
            (i1, i2, b, c, raw_det)
        }
    };

    if !det.is_finite() || det.abs() < config.min_determinant {
        return Ok(None);
    }

    let inv_matrix = invert_3x3_columns(a, v1, v2, det)?;
    let solid_angle_sr = spherical_solid_angle(a, v1, v2, det);
    let centroid = a.add(v1).add(v2).try_normalize()?;

    Ok(Some(SpeakerTriplet3d {
        speakers: [i0, idx1, idx2],
        inv_matrix,
        determinant: det,
        solid_angle_sr,
        centroid,
        min_edge_angle_deg: min_edge,
        max_edge_angle_deg: max_edge,
    }))
}

fn invert_3x3_columns(a: Vec3, b: Vec3, c: Vec3, det: f64) -> Result<[[f64; 3]; 3], VbapError> {
    if !det.is_finite() || det.abs() <= EPS_VECTOR_ZERO {
        return Err(VbapError::MeshBuildFailed {
            reason: "三维矩阵奇异，无法求逆".to_string(),
        });
    }
    let inv_det = 1.0 / det;
    let r0 = b.cross(c).scale(inv_det);
    let r1 = c.cross(a).scale(inv_det);
    let r2 = a.cross(b).scale(inv_det);
    Ok([[r0.x, r0.y, r0.z], [r1.x, r1.y, r1.z], [r2.x, r2.y, r2.z]])
}

fn spherical_solid_angle(a: Vec3, b: Vec3, c: Vec3, det: f64) -> f64 {
    let numerator = det.abs();
    let denominator = 1.0 + a.dot(b) + b.dot(c) + c.dot(a);
    let omega = 2.0 * numerator.atan2(denominator);
    if omega < 0.0 {
        omega + 2.0 * PI
    } else if omega > FULL_SPHERE_SR {
        FULL_SPHERE_SR
    } else {
        omega
    }
}

fn orthonormal_basis(normal: Vec3) -> (Vec3, Vec3) {
    let helper = if normal.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let u_raw = normal.cross(helper);
    let u_len = u_raw.norm();
    let u = if u_len > EPS_VECTOR_ZERO {
        u_raw.scale(1.0 / u_len)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let v = normal.cross(u);
    (u, v)
}

fn nearest_speaker_index(
    speakers: &[SpeakerSpec],
    direction: Vec3,
    mode: VbapMode,
) -> Result<usize, VbapError> {
    let mut best_idx = 0usize;
    let mut best_dot = f64::NEG_INFINITY;
    for (idx, spk) in speakers.iter().enumerate() {
        let dot = match mode {
            VbapMode::Mode2d => {
                let a = project_xy_unit(spk.direction)?;
                let b = project_xy_unit(direction)?;
                a[0] * b[0] + a[1] * b[1]
            }
            VbapMode::Mode3d => spk.direction.dot(direction),
        };
        if dot > best_dot {
            best_dot = dot;
            best_idx = idx;
        }
    }
    Ok(best_idx)
}

fn compute_norm(values: &[f64], mode: NormalizationMode) -> Result<f64, VbapError> {
    match mode {
        NormalizationMode::Energy => {
            let sum_sq: f64 = values.iter().map(|v| v * v).sum();
            if !sum_sq.is_finite() || sum_sq <= 0.0 {
                return Err(VbapError::InvalidGainResult);
            }
            Ok(sum_sq.sqrt())
        }
        NormalizationMode::Amplitude => {
            let sum_abs: f64 = values.iter().map(|v| v.abs()).sum();
            if !sum_abs.is_finite() || sum_abs <= 0.0 {
                return Err(VbapError::InvalidGainResult);
            }
            Ok(sum_abs)
        }
        NormalizationMode::Custom { exponent } => {
            if !exponent.is_finite() || exponent <= 0.0 {
                return Err(VbapError::InvalidNormalizationExponent { value: exponent });
            }
            let sum_pow: f64 = values.iter().map(|v| v.abs().powf(exponent)).sum();
            if !sum_pow.is_finite() || sum_pow <= 0.0 {
                return Err(VbapError::InvalidGainResult);
            }
            Ok(sum_pow.powf(1.0 / exponent))
        }
    }
}

#[cfg(test)]
mod tests;
