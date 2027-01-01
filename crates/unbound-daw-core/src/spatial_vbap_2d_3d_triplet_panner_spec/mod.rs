use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

#[cfg(test)]
mod tests;

const EPSILON: f64 = 1e-9;
const MATRIX_DET_MIN: f64 = 1e-5;
const GAIN_NEG_TOLERANCE: f64 = -1e-6;
const PLANAR_ELEVATION_TOL_DEG: f64 = 1.0;
const MAX_PAIR_SPAN_DEG: f64 = 179.0;
const DUPLICATE_DIR_COS_THRESHOLD: f64 = 0.9998476951563913;
const HULL_PLANE_TOL: f64 = 1e-6;
const HULL_OUTSIDE_TOL: f64 = 1e-7;
const MAX_VIRTUAL_SOURCES: usize = 64;
const MAX_MDAP_RINGS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VbapSpecError {
    NonFiniteInput {
        field: &'static str,
    },
    ElevationOutOfRange,
    SpreadOutOfRange,
    InvalidVirtualSourceCount(usize),
    InvalidRingCount(usize),
    ZeroLengthVector,
    DuplicateSpeakerId(u16),
    DuplicateSpeakerDirection {
        first_id: u16,
        second_id: u16,
    },
    InsufficientSpeakers {
        mode: &'static str,
        required: usize,
        actual: usize,
    },
    SpeakerElevationNotPlanar(u16),
    SingularOrCoplanarLayout,
    NoValidPairsOrTriplets,
}

impl fmt::Display for VbapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "输入参数非有限数值：{field}")
            }
            Self::ElevationOutOfRange => {
                write!(f, "仰角超出有效范围，必须位于负九十度至正九十度之间")
            }
            Self::SpreadOutOfRange => {
                write!(f, "声源扩散度超出有效范围，必须位于零至一之间")
            }
            Self::InvalidVirtualSourceCount(count) => {
                write!(
                    f,
                    "多方向扩散虚拟声源数量无效：{count}，允许范围为一至六十四"
                )
            }
            Self::InvalidRingCount(count) => {
                write!(f, "多方向扩散同心环数量无效：{count}，允许范围为一至八")
            }
            Self::ZeroLengthVector => {
                write!(f, "方向向量长度为零，无法执行单位化换算")
            }
            Self::DuplicateSpeakerId(id) => {
                write!(f, "扬声器编号重复：{id}")
            }
            Self::DuplicateSpeakerDirection {
                first_id,
                second_id,
            } => {
                write!(
                    f,
                    "扬声器空间方向重合或夹角过小：编号 {first_id} 与编号 {second_id}"
                )
            }
            Self::InsufficientSpeakers {
                mode,
                required,
                actual,
            } => {
                write!(
                    f,
                    "{mode}声像模式至少需要 {required} 只扬声器，当前仅提供 {actual} 只"
                )
            }
            Self::SpeakerElevationNotPlanar(id) => {
                write!(
                    f,
                    "二维水平声像模式要求全部扬声器位于水平面，编号 {id} 的仰角超出容差"
                )
            }
            Self::SingularOrCoplanarLayout => {
                write!(
                    f,
                    "扬声器阵列共面或基矩阵奇异，无法构建有效的三维球面三角剖分"
                )
            }
            Self::NoValidPairsOrTriplets => {
                write!(f, "当前扬声器阵列未能生成任何有效的相邻配对或球面三元组")
            }
        }
    }
}

impl std::error::Error for VbapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(VbapSpecError::NonFiniteInput { field: "方位角" });
        }
        if !elevation_deg.is_finite() {
            return Err(VbapSpecError::NonFiniteInput { field: "仰角" });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(VbapSpecError::ElevationOutOfRange);
        }
        let normalized_az = normalize_azimuth_deg(azimuth_deg)?;
        Ok(Self {
            azimuth_deg: normalized_az,
            elevation_deg,
        })
    }

    pub fn to_unit_vec(self) -> Result<UnitVec3, VbapSpecError> {
        UnitVec3::from_spherical(self)
    }
}

pub fn normalize_azimuth_deg(deg: f64) -> Result<f64, VbapSpecError> {
    if !deg.is_finite() {
        return Err(VbapSpecError::NonFiniteInput { field: "方位角" });
    }
    let mut wrapped = deg % 360.0;
    if wrapped <= -180.0 {
        wrapped += 360.0;
    } else if wrapped > 180.0 {
        wrapped -= 360.0;
    }
    if wrapped.abs() < 1e-12 {
        wrapped = 0.0;
    }
    Ok(wrapped)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitVec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl UnitVec3 {
    pub fn from_components(x: f64, y: f64, z: f64) -> Result<Self, VbapSpecError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(VbapSpecError::NonFiniteInput {
                field: "方向向量"
            });
        }
        let norm = (x * x + y * y + z * z).sqrt();
        if norm <= EPSILON {
            return Err(VbapSpecError::ZeroLengthVector);
        }
        Ok(Self {
            x: x / norm,
            y: y / norm,
            z: z / norm,
        })
    }

    pub fn from_spherical(dir: SphericalDirection) -> Result<Self, VbapSpecError> {
        let validated = SphericalDirection::new(dir.azimuth_deg, dir.elevation_deg)?;
        let az = validated.azimuth_deg.to_radians();
        let el = validated.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = -az.sin() * cos_el;
        let y = az.cos() * cos_el;
        let z = el.sin();
        Self::from_components(x, y, z)
    }

    pub fn to_spherical(self) -> SphericalDirection {
        let clamped_z = self.z.clamp(-1.0, 1.0);
        let elevation_deg = clamped_z.asin().to_degrees();
        let horiz = self.x.hypot(self.y);
        let azimuth_deg = if horiz <= 1e-12 {
            0.0
        } else {
            let raw = (-self.x).atan2(self.y).to_degrees();
            if raw <= -180.0 {
                raw + 360.0
            } else if raw > 180.0 {
                raw - 360.0
            } else if raw.abs() < 1e-12 {
                0.0
            } else {
                raw
            }
        };
        SphericalDirection {
            azimuth_deg,
            elevation_deg,
        }
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross_raw(self, other: Self) -> [f64; 3] {
        [
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        ]
    }

    pub fn angular_distance_deg(self, other: Self) -> f64 {
        self.dot(other).clamp(-1.0, 1.0).acos().to_degrees()
    }

    fn as_array(self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSpec {
    pub id: u16,
    pub label: String,
    pub direction: SphericalDirection,
    pub unit_vec: UnitVec3,
}

impl SpeakerSpec {
    pub fn new(
        id: u16,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapSpecError> {
        let direction = SphericalDirection::new(azimuth_deg, elevation_deg)?;
        let unit_vec = UnitVec3::from_spherical(direction)?;
        Ok(Self {
            id,
            label: label.into(),
            direction,
            unit_vec,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeakerLayoutPreset {
    Stereo,
    Quadraphonic,
    Surround51,
    Surround71,
    Dome714,
    Octahedron3D,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayout {
    speakers: Vec<SpeakerSpec>,
}

impl SpeakerLayout {
    pub fn new(speakers: Vec<SpeakerSpec>) -> Result<Self, VbapSpecError> {
        let mut seen_ids = BTreeSet::new();
        for spk in &speakers {
            if !seen_ids.insert(spk.id) {
                return Err(VbapSpecError::DuplicateSpeakerId(spk.id));
            }
        }
        for i in 0..speakers.len() {
            for j in (i + 1)..speakers.len() {
                if speakers[i].unit_vec.dot(speakers[j].unit_vec) > DUPLICATE_DIR_COS_THRESHOLD {
                    return Err(VbapSpecError::DuplicateSpeakerDirection {
                        first_id: speakers[i].id,
                        second_id: speakers[j].id,
                    });
                }
            }
        }
        Ok(Self { speakers })
    }

    pub fn from_preset(preset: SpeakerLayoutPreset) -> Result<Self, VbapSpecError> {
        let defs: &[(&str, f64, f64)] = match preset {
            SpeakerLayoutPreset::Stereo => &[("L", 30.0, 0.0), ("R", -30.0, 0.0)],
            SpeakerLayoutPreset::Quadraphonic => &[
                ("FL", 45.0, 0.0),
                ("FR", -45.0, 0.0),
                ("RL", 135.0, 0.0),
                ("RR", -135.0, 0.0),
            ],
            SpeakerLayoutPreset::Surround51 => &[
                ("L", 30.0, 0.0),
                ("R", -30.0, 0.0),
                ("C", 0.0, 0.0),
                ("Ls", 110.0, 0.0),
                ("Rs", -110.0, 0.0),
            ],
            SpeakerLayoutPreset::Surround71 => &[
                ("L", 30.0, 0.0),
                ("R", -30.0, 0.0),
                ("C", 0.0, 0.0),
                ("Ls", 90.0, 0.0),
                ("Rs", -90.0, 0.0),
                ("Lrs", 135.0, 0.0),
                ("Rrs", -135.0, 0.0),
            ],
            SpeakerLayoutPreset::Dome714 => &[
                ("L", 30.0, 0.0),
                ("R", -30.0, 0.0),
                ("C", 0.0, 0.0),
                ("Ls", 90.0, 0.0),
                ("Rs", -90.0, 0.0),
                ("Lrs", 135.0, 0.0),
                ("Rrs", -135.0, 0.0),
                ("Ltf", 45.0, 45.0),
                ("Rtf", -45.0, 45.0),
                ("Ltr", 135.0, 45.0),
                ("Rtr", -135.0, 45.0),
            ],
            SpeakerLayoutPreset::Octahedron3D => &[
                ("F", 0.0, 0.0),
                ("L", 90.0, 0.0),
                ("B", 180.0, 0.0),
                ("R", -90.0, 0.0),
                ("T", 0.0, 90.0),
                ("D", 0.0, -90.0),
            ],
        };
        let mut speakers = Vec::with_capacity(defs.len());
        for (idx, (label, az, el)) in defs.iter().enumerate() {
            speakers.push(SpeakerSpec::new(idx as u16, *label, *az, *el)?);
        }
        Self::new(speakers)
    }

    pub fn speakers(&self) -> &[SpeakerSpec] {
        &self.speakers
    }

    pub fn is_coplanar_with_origin(&self) -> bool {
        if self.speakers.len() < 3 {
            return true;
        }
        for i in 0..self.speakers.len() {
            for j in (i + 1)..self.speakers.len() {
                for k in (j + 1)..self.speakers.len() {
                    let det = det3(
                        self.speakers[i].unit_vec.as_array(),
                        self.speakers[j].unit_vec.as_array(),
                        self.speakers[k].unit_vec.as_array(),
                    );
                    if det.abs() > MATRIX_DET_MIN {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub fn elevation_bounds_deg(&self) -> Option<(f64, f64)> {
        let mut iter = self.speakers.iter();
        let first = iter.next()?;
        let mut min_el = first.direction.elevation_deg;
        let mut max_el = first.direction.elevation_deg;
        for spk in iter {
            if spk.direction.elevation_deg < min_el {
                min_el = spk.direction.elevation_deg;
            }
            if spk.direction.elevation_deg > max_el {
                max_el = spk.direction.elevation_deg;
            }
        }
        Some((min_el, max_el))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanningGains {
    pub gains_by_speaker: BTreeMap<u16, f64>,
    pub active_speakers: Vec<(u16, f64)>,
    pub fallback_used: bool,
}

impl PanningGains {
    pub fn gain_for(&self, speaker_id: u16) -> f64 {
        match self.gains_by_speaker.get(&speaker_id) {
            Some(&gain) => gain,
            None => 0.0,
        }
    }

    pub fn power_sum(&self) -> f64 {
        self.gains_by_speaker.values().map(|g| g * g).sum()
    }

    pub fn active_count(&self) -> usize {
        self.active_speakers.len()
    }

    pub fn participation_ratio(&self) -> f64 {
        let sum_sq = self.power_sum();
        let sum_fourth: f64 = self
            .gains_by_speaker
            .values()
            .map(|g| {
                let sq = g * g;
                sq * sq
            })
            .sum();
        if sum_fourth <= EPSILON {
            0.0
        } else {
            (sum_sq * sum_sq) / sum_fourth
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MdapConfig {
    pub spread: f64,
    pub virtual_source_count: usize,
    pub ring_count: usize,
}

impl MdapConfig {
    pub fn new(
        spread: f64,
        virtual_source_count: usize,
        ring_count: usize,
    ) -> Result<Self, VbapSpecError> {
        if !spread.is_finite() {
            return Err(VbapSpecError::NonFiniteInput { field: "扩散度" });
        }
        if !(0.0..=1.0).contains(&spread) {
            return Err(VbapSpecError::SpreadOutOfRange);
        }
        if virtual_source_count == 0 || virtual_source_count > MAX_VIRTUAL_SOURCES {
            return Err(VbapSpecError::InvalidVirtualSourceCount(
                virtual_source_count,
            ));
        }
        if ring_count == 0 || ring_count > MAX_MDAP_RINGS {
            return Err(VbapSpecError::InvalidRingCount(ring_count));
        }
        Ok(Self {
            spread,
            virtual_source_count,
            ring_count,
        })
    }

    pub fn with_spread(spread: f64) -> Result<Self, VbapSpecError> {
        Self::new(spread, 8, 2)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MdapPanningResult {
    pub gains: PanningGains,
    pub virtual_directions: Vec<UnitVec3>,
    pub spread: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dPair {
    pub first_id: u16,
    pub second_id: u16,
    pub span_deg: f64,
    pub inv_matrix: [[f64; 2]; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap2dPanner {
    speakers: Vec<SpeakerSpec>,
    pairs: Vec<Vbap2dPair>,
}

impl Vbap2dPanner {
    pub fn from_layout(layout: &SpeakerLayout) -> Result<Self, VbapSpecError> {
        let speakers = layout.speakers();
        if speakers.len() < 2 {
            return Err(VbapSpecError::InsufficientSpeakers {
                mode: "二维",
                required: 2,
                actual: speakers.len(),
            });
        }
        for spk in speakers {
            if spk.direction.elevation_deg.abs() > PLANAR_ELEVATION_TOL_DEG {
                return Err(VbapSpecError::SpeakerElevationNotPlanar(spk.id));
            }
        }
        let mut sorted: Vec<SpeakerSpec> = speakers.to_vec();
        sorted.sort_by(|a, b| {
            a.direction
                .azimuth_deg
                .total_cmp(&b.direction.azimuth_deg)
                .then_with(|| a.id.cmp(&b.id))
        });

        let n = sorted.len();
        let mut pairs = Vec::new();
        for i in 0..n {
            let a = &sorted[i];
            let b = &sorted[(i + 1) % n];
            let mut span = b.direction.azimuth_deg - a.direction.azimuth_deg;
            if span <= 0.0 {
                span += 360.0;
            }
            if span >= MAX_PAIR_SPAN_DEG {
                continue;
            }
            let ax = a.unit_vec.x;
            let ay = a.unit_vec.y;
            let bx = b.unit_vec.x;
            let by = b.unit_vec.y;
            let det = ax * by - bx * ay;
            if det.abs() <= MATRIX_DET_MIN {
                continue;
            }
            let inv_matrix = [[by / det, -bx / det], [-ay / det, ax / det]];
            pairs.push(Vbap2dPair {
                first_id: a.id,
                second_id: b.id,
                span_deg: span,
                inv_matrix,
            });
        }

        if pairs.is_empty() {
            return Err(VbapSpecError::NoValidPairsOrTriplets);
        }

        Ok(Self {
            speakers: speakers.to_vec(),
            pairs,
        })
    }

    pub fn pairs(&self) -> &[Vbap2dPair] {
        &self.pairs
    }

    pub fn pan_direction(&self, dir: SphericalDirection) -> Result<PanningGains, VbapSpecError> {
        let vec = UnitVec3::from_spherical(dir)?;
        self.pan_unit_vec(vec)
    }

    pub fn pan_unit_vec(&self, vec: UnitVec3) -> Result<PanningGains, VbapSpecError> {
        let horiz = vec.x.hypot(vec.y);
        if horiz <= EPSILON {
            let count = self.speakers.len() as f64;
            let equal_gain = (1.0 / count).sqrt();
            let raw: Vec<(u16, f64)> = self.speakers.iter().map(|s| (s.id, equal_gain)).collect();
            return Ok(build_normalized_gains(&self.speakers, &raw, true));
        }
        let px = vec.x / horiz;
        let py = vec.y / horiz;

        let mut best_pair: Option<(u16, u16, f64, f64, f64)> = None;
        for pair in &self.pairs {
            let ga = pair.inv_matrix[0][0] * px + pair.inv_matrix[0][1] * py;
            let gb = pair.inv_matrix[1][0] * px + pair.inv_matrix[1][1] * py;
            if ga >= GAIN_NEG_TOLERANCE && gb >= GAIN_NEG_TOLERANCE {
                let margin = ga.min(gb);
                let should_replace = match best_pair {
                    None => true,
                    Some((_, _, _, _, prev_margin)) => margin > prev_margin,
                };
                if should_replace {
                    best_pair = Some((
                        pair.first_id,
                        pair.second_id,
                        ga.max(0.0),
                        gb.max(0.0),
                        margin,
                    ));
                }
            }
        }

        if let Some((id_a, id_b, ga, gb, _)) = best_pair {
            return Ok(build_normalized_gains(
                &self.speakers,
                &[(id_a, ga), (id_b, gb)],
                false,
            ));
        }

        let mut nearest_id = self.speakers[0].id;
        let mut best_dot = f64::NEG_INFINITY;
        for spk in &self.speakers {
            let sh = spk.unit_vec.x.hypot(spk.unit_vec.y);
            if sh > EPSILON {
                let dot = (spk.unit_vec.x / sh) * px + (spk.unit_vec.y / sh) * py;
                if dot > best_dot {
                    best_dot = dot;
                    nearest_id = spk.id;
                }
            }
        }
        Ok(build_normalized_gains(
            &self.speakers,
            &[(nearest_id, 1.0)],
            true,
        ))
    }

    pub fn pan_mdap(
        &self,
        dir: SphericalDirection,
        config: MdapConfig,
    ) -> Result<MdapPanningResult, VbapSpecError> {
        let validated_dir = SphericalDirection::new(dir.azimuth_deg, dir.elevation_deg)?;
        let validated_cfg = MdapConfig::new(
            config.spread,
            config.virtual_source_count,
            config.ring_count,
        )?;

        if validated_cfg.spread <= EPSILON || validated_cfg.virtual_source_count == 1 {
            let center_vec = UnitVec3::from_spherical(validated_dir)?;
            let gains = self.pan_unit_vec(center_vec)?;
            return Ok(MdapPanningResult {
                gains,
                virtual_directions: vec![center_vec],
                spread: validated_cfg.spread,
            });
        }

        let count = validated_cfg.virtual_source_count;
        let mut virtual_directions = Vec::with_capacity(count);
        let half_angle_deg = validated_cfg.spread * 180.0;
        let full_circle = (validated_cfg.spread - 1.0).abs() <= 1e-9;

        for k in 0..count {
            let offset_deg = if full_circle {
                360.0 * (k as f64) / (count as f64)
            } else {
                -half_angle_deg + (2.0 * half_angle_deg) * (k as f64) / ((count - 1) as f64)
            };
            let v_dir = SphericalDirection::new(validated_dir.azimuth_deg + offset_deg, 0.0)?;
            virtual_directions.push(UnitVec3::from_spherical(v_dir)?);
        }

        let mut accum: BTreeMap<u16, f64> = self.speakers.iter().map(|s| (s.id, 0.0)).collect();
        let mut any_fallback = false;
        for v_vec in &virtual_directions {
            let g = self.pan_unit_vec(*v_vec)?;
            if g.fallback_used {
                any_fallback = true;
            }
            for (id, val) in g.gains_by_speaker {
                if let Some(entry) = accum.get_mut(&id) {
                    *entry += val;
                }
            }
        }

        let raw: Vec<(u16, f64)> = accum.into_iter().collect();
        let gains = build_normalized_gains(&self.speakers, &raw, any_fallback);
        Ok(MdapPanningResult {
            gains,
            virtual_directions,
            spread: validated_cfg.spread,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationFallbackMode {
    ClampToElevationBounds,
    ProjectToNearestEdgeOrSpeaker,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap3dTriplet {
    pub speaker_ids: [u16; 3],
    pub inv_matrix: [[f64; 3]; 3],
    pub determinant: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap3dPanner {
    speakers: Vec<SpeakerSpec>,
    triplets: Vec<Vbap3dTriplet>,
    min_elevation_deg: f64,
    max_elevation_deg: f64,
}

impl Vbap3dPanner {
    pub fn from_layout(layout: &SpeakerLayout) -> Result<Self, VbapSpecError> {
        let speakers = layout.speakers();
        if speakers.len() < 3 {
            return Err(VbapSpecError::InsufficientSpeakers {
                mode: "三维",
                required: 3,
                actual: speakers.len(),
            });
        }
        if layout.is_coplanar_with_origin() {
            return Err(VbapSpecError::SingularOrCoplanarLayout);
        }

        let (min_el, max_el) = match layout.elevation_bounds_deg() {
            Some(bounds) => bounds,
            None => return Err(VbapSpecError::SingularOrCoplanarLayout),
        };

        let triplets = build_spherical_delaunay_triplets(speakers)?;
        if triplets.is_empty() {
            return Err(VbapSpecError::NoValidPairsOrTriplets);
        }

        Ok(Self {
            speakers: speakers.to_vec(),
            triplets,
            min_elevation_deg: min_el,
            max_elevation_deg: max_el,
        })
    }

    pub fn triplets(&self) -> &[Vbap3dTriplet] {
        &self.triplets
    }

    pub fn elevation_bounds_deg(&self) -> (f64, f64) {
        (self.min_elevation_deg, self.max_elevation_deg)
    }

    pub fn pan_direction(
        &self,
        dir: SphericalDirection,
        fallback_mode: ElevationFallbackMode,
    ) -> Result<PanningGains, VbapSpecError> {
        let vec = UnitVec3::from_spherical(dir)?;
        self.pan_unit_vec(vec, fallback_mode)
    }

    pub fn pan_unit_vec(
        &self,
        vec: UnitVec3,
        fallback_mode: ElevationFallbackMode,
    ) -> Result<PanningGains, VbapSpecError> {
        if let Some(raw) = self.solve_strict_triplet(vec) {
            return Ok(build_normalized_gains(&self.speakers, &raw, false));
        }

        if fallback_mode == ElevationFallbackMode::ClampToElevationBounds {
            let sph = vec.to_spherical();
            let clamped_el = sph
                .elevation_deg
                .clamp(self.min_elevation_deg, self.max_elevation_deg);
            let clamped_dir = SphericalDirection::new(sph.azimuth_deg, clamped_el)?;
            let clamped_vec = UnitVec3::from_spherical(clamped_dir)?;
            if let Some(raw) = self.solve_strict_triplet(clamped_vec) {
                return Ok(build_normalized_gains(&self.speakers, &raw, true));
            }
            return Ok(self.project_to_nearest_edge_or_speaker(clamped_vec));
        }

        Ok(self.project_to_nearest_edge_or_speaker(vec))
    }

    pub fn pan_mdap(
        &self,
        dir: SphericalDirection,
        config: MdapConfig,
        fallback_mode: ElevationFallbackMode,
    ) -> Result<MdapPanningResult, VbapSpecError> {
        let validated_dir = SphericalDirection::new(dir.azimuth_deg, dir.elevation_deg)?;
        let validated_cfg = MdapConfig::new(
            config.spread,
            config.virtual_source_count,
            config.ring_count,
        )?;
        let center_vec = UnitVec3::from_spherical(validated_dir)?;

        if validated_cfg.spread <= EPSILON {
            let gains = self.pan_unit_vec(center_vec, fallback_mode)?;
            return Ok(MdapPanningResult {
                gains,
                virtual_directions: vec![center_vec],
                spread: validated_cfg.spread,
            });
        }

        let (basis_u, basis_v) = build_tangent_frame(center_vec)?;
        let max_cone_rad = validated_cfg.spread * PI;
        let per_ring = validated_cfg.virtual_source_count;
        let mut virtual_directions = Vec::with_capacity(1 + per_ring * validated_cfg.ring_count);
        virtual_directions.push(center_vec);

        let ring_divisor = validated_cfg.ring_count as f64 + 0.5;
        for ring in 1..=validated_cfg.ring_count {
            let theta = max_cone_rad * (ring as f64) / ring_divisor;
            let cos_t = theta.cos();
            let sin_t = theta.sin();
            let phase = if ring % 2 == 0 {
                PI / (per_ring as f64)
            } else {
                0.0
            };
            for k in 0..per_ring {
                let phi = 2.0 * PI * (k as f64) / (per_ring as f64) + phase;
                let cos_p = phi.cos();
                let sin_p = phi.sin();
                let vx = center_vec.x * cos_t + (basis_u.x * cos_p + basis_v.x * sin_p) * sin_t;
                let vy = center_vec.y * cos_t + (basis_u.y * cos_p + basis_v.y * sin_p) * sin_t;
                let vz = center_vec.z * cos_t + (basis_u.z * cos_p + basis_v.z * sin_p) * sin_t;
                virtual_directions.push(UnitVec3::from_components(vx, vy, vz)?);
            }
        }

        let mut accum: BTreeMap<u16, f64> = self.speakers.iter().map(|s| (s.id, 0.0)).collect();
        let mut any_fallback = false;
        for v_vec in &virtual_directions {
            let g = self.pan_unit_vec(*v_vec, fallback_mode)?;
            if g.fallback_used {
                any_fallback = true;
            }
            for (id, val) in g.gains_by_speaker {
                if let Some(entry) = accum.get_mut(&id) {
                    *entry += val;
                }
            }
        }

        let raw: Vec<(u16, f64)> = accum.into_iter().collect();
        let gains = build_normalized_gains(&self.speakers, &raw, any_fallback);
        Ok(MdapPanningResult {
            gains,
            virtual_directions,
            spread: validated_cfg.spread,
        })
    }

    fn solve_strict_triplet(&self, vec: UnitVec3) -> Option<[(u16, f64); 3]> {
        let p = vec.as_array();
        let mut best: Option<([(u16, f64); 3], f64)> = None;
        for triplet in &self.triplets {
            let g = mul_mat3_vec3(triplet.inv_matrix, p);
            if g[0] >= GAIN_NEG_TOLERANCE
                && g[1] >= GAIN_NEG_TOLERANCE
                && g[2] >= GAIN_NEG_TOLERANCE
            {
                let margin = g[0].min(g[1]).min(g[2]);
                let should_replace = match best {
                    None => true,
                    Some((_, prev_margin)) => margin > prev_margin,
                };
                if should_replace {
                    best = Some((
                        [
                            (triplet.speaker_ids[0], g[0].max(0.0)),
                            (triplet.speaker_ids[1], g[1].max(0.0)),
                            (triplet.speaker_ids[2], g[2].max(0.0)),
                        ],
                        margin,
                    ));
                }
            }
        }
        best.map(|(raw, _)| raw)
    }

    fn project_to_nearest_edge_or_speaker(&self, vec: UnitVec3) -> PanningGains {
        let mut speaker_by_id: BTreeMap<u16, UnitVec3> = BTreeMap::new();
        for spk in &self.speakers {
            speaker_by_id.insert(spk.id, spk.unit_vec);
        }

        let mut unique_edges: BTreeSet<(u16, u16)> = BTreeSet::new();
        for triplet in &self.triplets {
            let ids = triplet.speaker_ids;
            for (a, b) in [(ids[0], ids[1]), (ids[1], ids[2]), (ids[2], ids[0])] {
                let ordered = if a < b { (a, b) } else { (b, a) };
                unique_edges.insert(ordered);
            }
        }

        let mut best_dot = f64::NEG_INFINITY;
        let mut best_raw: Vec<(u16, f64)> = Vec::new();

        for (id_a, id_b) in unique_edges {
            if let (Some(&ua), Some(&ub)) = (speaker_by_id.get(&id_a), speaker_by_id.get(&id_b)) {
                let a_dot_b = ua.dot(ub);
                let denom = 1.0 - a_dot_b * a_dot_b;
                if denom > MATRIX_DET_MIN {
                    let pa = vec.dot(ua);
                    let pb = vec.dot(ub);
                    let ga = (pa - a_dot_b * pb) / denom;
                    let gb = (pb - a_dot_b * pa) / denom;
                    if ga >= 0.0 && gb >= 0.0 {
                        let px = ga * ua.x + gb * ub.x;
                        let py = ga * ua.y + gb * ub.y;
                        let pz = ga * ua.z + gb * ub.z;
                        let norm = (px * px + py * py + pz * pz).sqrt();
                        if norm > EPSILON {
                            let cos_sim = (px * vec.x + py * vec.y + pz * vec.z) / norm;
                            if cos_sim > best_dot {
                                best_dot = cos_sim;
                                best_raw = vec![(id_a, ga), (id_b, gb)];
                            }
                        }
                    }
                }
            }
        }

        for spk in &self.speakers {
            let dot = spk.unit_vec.dot(vec);
            if dot > best_dot {
                best_dot = dot;
                best_raw = vec![(spk.id, 1.0)];
            }
        }

        build_normalized_gains(&self.speakers, &best_raw, true)
    }
}

fn build_normalized_gains(
    speakers: &[SpeakerSpec],
    raw: &[(u16, f64)],
    fallback_used: bool,
) -> PanningGains {
    let mut gains_by_speaker: BTreeMap<u16, f64> = speakers.iter().map(|s| (s.id, 0.0)).collect();
    for &(id, val) in raw {
        if let Some(entry) = gains_by_speaker.get_mut(&id) {
            *entry += val.max(0.0);
        }
    }
    let norm = gains_by_speaker.values().map(|g| g * g).sum::<f64>().sqrt();
    if norm > EPSILON {
        for g in gains_by_speaker.values_mut() {
            *g /= norm;
            if *g < 1e-12 {
                *g = 0.0;
            }
        }
    }
    let active_speakers: Vec<(u16, f64)> = gains_by_speaker
        .iter()
        .filter(|(_, g)| **g > 1e-9)
        .map(|(&id, &g)| (id, g))
        .collect();
    PanningGains {
        gains_by_speaker,
        active_speakers,
        fallback_used,
    }
}

fn build_spherical_delaunay_triplets(
    speakers: &[SpeakerSpec],
) -> Result<Vec<Vbap3dTriplet>, VbapSpecError> {
    let real_count = speakers.len();
    let origin_idx = real_count;
    let mut points: Vec<[f64; 3]> = speakers.iter().map(|s| s.unit_vec.as_array()).collect();
    points.push([0.0, 0.0, 0.0]);
    let total = points.len();

    let mut centroid = [0.0; 3];
    for p in &points {
        centroid[0] += p[0];
        centroid[1] += p[1];
        centroid[2] += p[2];
    }
    centroid[0] /= total as f64;
    centroid[1] /= total as f64;
    centroid[2] /= total as f64;

    let mut unique_faces: BTreeMap<Vec<usize>, [f64; 3]> = BTreeMap::new();

    for i in 0..total {
        for j in (i + 1)..total {
            for k in (j + 1)..total {
                let e1 = sub3(points[j], points[i]);
                let e2 = sub3(points[k], points[i]);
                let raw_n = cross3(e1, e2);
                let n_len = norm3(raw_n);
                if n_len <= EPSILON {
                    continue;
                }
                let mut normal = [raw_n[0] / n_len, raw_n[1] / n_len, raw_n[2] / n_len];
                let to_face = sub3(points[i], centroid);
                let side = dot3(normal, to_face);
                if side.abs() <= EPSILON {
                    continue;
                }
                if side < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }

                let mut is_hull_face = true;
                let mut on_plane = Vec::new();
                for (m, pt) in points.iter().enumerate() {
                    let dist = dot3(normal, sub3(*pt, points[i]));
                    if dist > HULL_OUTSIDE_TOL {
                        is_hull_face = false;
                        break;
                    }
                    if dist.abs() <= HULL_PLANE_TOL {
                        on_plane.push(m);
                    }
                }

                if is_hull_face && on_plane.len() >= 3 {
                    on_plane.sort_unstable();
                    unique_faces.entry(on_plane).or_insert(normal);
                }
            }
        }
    }

    let mut triplets = Vec::new();
    let mut seen_triplets: BTreeSet<[u16; 3]> = BTreeSet::new();

    for (face_vertices, normal) in unique_faces {
        if face_vertices.contains(&origin_idx) {
            continue;
        }
        let ordered = order_coplanar_polygon(&points, &face_vertices, normal);
        if ordered.len() < 3 {
            continue;
        }
        let anchor = ordered[0];
        for t in 1..(ordered.len() - 1) {
            let idx_b = ordered[t];
            let idx_c = ordered[t + 1];
            let sa = &speakers[anchor];
            let sb = &speakers[idx_b];
            let sc = &speakers[idx_c];
            let det = det3(
                sa.unit_vec.as_array(),
                sb.unit_vec.as_array(),
                sc.unit_vec.as_array(),
            );
            if det.abs() <= MATRIX_DET_MIN {
                continue;
            }
            let mut canonical_ids = [sa.id, sb.id, sc.id];
            canonical_ids.sort_unstable();
            if !seen_triplets.insert(canonical_ids) {
                continue;
            }
            if let Some(inv_matrix) = invert_mat3_cols(
                sa.unit_vec.as_array(),
                sb.unit_vec.as_array(),
                sc.unit_vec.as_array(),
            ) {
                triplets.push(Vbap3dTriplet {
                    speaker_ids: [sa.id, sb.id, sc.id],
                    inv_matrix,
                    determinant: det,
                });
            }
        }
    }

    if triplets.is_empty() {
        return Err(VbapSpecError::NoValidPairsOrTriplets);
    }
    Ok(triplets)
}

fn order_coplanar_polygon(points: &[[f64; 3]], indices: &[usize], normal: [f64; 3]) -> Vec<usize> {
    let mut center = [0.0; 3];
    for &idx in indices {
        center[0] += points[idx][0];
        center[1] += points[idx][1];
        center[2] += points[idx][2];
    }
    let count = indices.len() as f64;
    center[0] /= count;
    center[1] /= count;
    center[2] /= count;

    let ref_axis = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let raw_u = cross3(normal, ref_axis);
    let u_len = norm3(raw_u);
    let u = [raw_u[0] / u_len, raw_u[1] / u_len, raw_u[2] / u_len];
    let v = cross3(normal, u);

    let mut keyed: Vec<(usize, f64)> = indices
        .iter()
        .map(|&idx| {
            let rel = sub3(points[idx], center);
            let angle = dot3(rel, v).atan2(dot3(rel, u));
            (idx, angle)
        })
        .collect();
    keyed.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    keyed.into_iter().map(|(idx, _)| idx).collect()
}

fn build_tangent_frame(axis: UnitVec3) -> Result<(UnitVec3, UnitVec3), VbapSpecError> {
    let ref_vec = if axis.z.abs() < 0.9 {
        UnitVec3 {
            x: 0.0,
            y: 0.0,
            z: 1.0,
        }
    } else {
        UnitVec3 {
            x: 1.0,
            y: 0.0,
            z: 0.0,
        }
    };
    let raw_u = axis.cross_raw(ref_vec);
    let u = UnitVec3::from_components(raw_u[0], raw_u[1], raw_u[2])?;
    let raw_v = axis.cross_raw(u);
    let v = UnitVec3::from_components(raw_v[0], raw_v[1], raw_v[2])?;
    Ok((u, v))
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm3(a: [f64; 3]) -> f64 {
    dot3(a, a).sqrt()
}

fn det3(c0: [f64; 3], c1: [f64; 3], c2: [f64; 3]) -> f64 {
    dot3(c0, cross3(c1, c2))
}

fn invert_mat3_cols(c0: [f64; 3], c1: [f64; 3], c2: [f64; 3]) -> Option<[[f64; 3]; 3]> {
    let det = det3(c0, c1, c2);
    if det.abs() <= MATRIX_DET_MIN {
        return None;
    }
    let r0 = cross3(c1, c2);
    let r1 = cross3(c2, c0);
    let r2 = cross3(c0, c1);
    Some([
        [r0[0] / det, r0[1] / det, r0[2] / det],
        [r1[0] / det, r1[1] / det, r1[2] / det],
        [r2[0] / det, r2[1] / det, r2[2] / det],
    ])
}

fn mul_mat3_vec3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}
