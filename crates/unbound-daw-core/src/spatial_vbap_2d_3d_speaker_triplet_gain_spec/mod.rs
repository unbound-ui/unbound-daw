use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VbapMode {
    TwoD,
    ThreeD,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerKind {
    Real,
    Virtual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VbapErrorCode {
    InvalidAngle,
    ZeroDirection,
    DuplicateSpeakerId,
    CoincidentSpeakers,
    InsufficientSpeakers,
    DegenerateLayout,
    NoValidPairOrTriplet,
    SingularBasis,
    InvalidParameter,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VbapError {
    pub code: VbapErrorCode,
    pub message: String,
}

impl VbapError {
    pub fn new(code: VbapErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for VbapError {}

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

    pub fn from_azimuth_elevation_deg(
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() {
            return Err(VbapError::new(
                VbapErrorCode::InvalidAngle,
                "方位角或仰角必须是有限浮点数",
            ));
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(VbapError::new(
                VbapErrorCode::InvalidAngle,
                "仰角必须位于 -90 到 90 度之间",
            ));
        }
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        Ok(Self {
            x: cos_el * az.sin(),
            y: cos_el * az.cos(),
            z: el.sin(),
        })
    }

    pub fn to_azimuth_elevation_deg(self) -> Result<(f64, f64), VbapError> {
        let unit = self.normalize()?;
        let clamped_z = unit.z.clamp(-1.0, 1.0);
        let el = clamped_z.asin().to_degrees();
        let az = unit.x.atan2(unit.y).to_degrees();
        Ok((az, el))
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

    pub fn normalize(self) -> Result<Self, VbapError> {
        if !self.is_finite() {
            return Err(VbapError::new(
                VbapErrorCode::ZeroDirection,
                "方向向量包含非有限数值",
            ));
        }
        let n = self.norm();
        if !n.is_finite() || n <= 1e-12 {
            return Err(VbapError::new(
                VbapErrorCode::ZeroDirection,
                "方向向量长度过小，无法归一化",
            ));
        }
        Ok(self.scale(1.0 / n))
    }

    pub fn project_xy_unit(self) -> Result<Self, VbapError> {
        if !self.is_finite() {
            return Err(VbapError::new(
                VbapErrorCode::ZeroDirection,
                "二维投影向量包含非有限数值",
            ));
        }
        let n = (self.x * self.x + self.y * self.y).sqrt();
        if !n.is_finite() || n <= 1e-12 {
            return Err(VbapError::new(
                VbapErrorCode::ZeroDirection,
                "方向向量在水平面上的投影为零",
            ));
        }
        Ok(Self {
            x: self.x / n,
            y: self.y / n,
            z: 0.0,
        })
    }

    pub fn angle_deg(self, other: Self) -> Result<f64, VbapError> {
        let a = self.normalize()?;
        let b = other.normalize()?;
        Ok(a.dot(b).clamp(-1.0, 1.0).acos().to_degrees())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: usize,
    pub label: String,
    pub position: Vec3,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub kind: SpeakerKind,
}

impl SpeakerNode {
    pub fn from_angles(
        id: usize,
        label: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
        kind: SpeakerKind,
    ) -> Result<Self, VbapError> {
        let pos = Vec3::from_azimuth_elevation_deg(azimuth_deg, elevation_deg)?;
        Ok(Self {
            id,
            label: label.into(),
            position: pos,
            azimuth_deg,
            elevation_deg,
            kind,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VirtualSpeakerSpec {
    pub id: usize,
    pub label: String,
    pub position: Vec3,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapLayoutConfig {
    pub mode: VbapMode,
    pub min_angular_separation_deg: f64,
    pub min_determinant: f64,
    pub gain_zero_epsilon: f64,
    pub enable_virtual_completion: bool,
    pub virtual_elevation_threshold_deg: f64,
    pub virtual_gap_threshold_deg: f64,
    pub hull_tolerance: f64,
    pub constant_power_normalize: bool,
}

impl Default for VbapLayoutConfig {
    fn default() -> Self {
        Self {
            mode: VbapMode::ThreeD,
            min_angular_separation_deg: 1.0,
            min_determinant: 1e-6,
            gain_zero_epsilon: 1e-9,
            enable_virtual_completion: true,
            virtual_elevation_threshold_deg: 45.0,
            virtual_gap_threshold_deg: 140.0,
            hull_tolerance: 1e-5,
            constant_power_normalize: true,
        }
    }
}

impl VbapLayoutConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.min_angular_separation_deg.is_finite()
            || self.min_angular_separation_deg <= 0.0
            || self.min_angular_separation_deg >= 180.0
        {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "最小扬声器角间隔必须位于 (0, 180) 度之间",
            ));
        }
        if !self.min_determinant.is_finite() || self.min_determinant <= 0.0 {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "最小行列式阈值必须为正有限数",
            ));
        }
        if !self.gain_zero_epsilon.is_finite() || self.gain_zero_epsilon < 0.0 {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "增益零值容差必须为非负有限数",
            ));
        }
        if !self.virtual_elevation_threshold_deg.is_finite()
            || !(0.0..=89.0).contains(&self.virtual_elevation_threshold_deg)
        {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "虚拟扬声器仰角阈值必须位于 [0, 89] 度之间",
            ));
        }
        if !self.virtual_gap_threshold_deg.is_finite()
            || !(30.0..=359.0).contains(&self.virtual_gap_threshold_deg)
        {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "虚拟扬声器间隙阈值必须位于 [30, 359] 度之间",
            ));
        }
        if !self.hull_tolerance.is_finite() || self.hull_tolerance < 0.0 {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "凸包平面容差必须为非负有限数",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerPair {
    pub speaker_indices: [usize; 2],
    pub inverse_basis: [[f64; 2]; 2],
    pub determinant: f64,
    pub span_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerTriplet {
    pub speaker_indices: [usize; 3],
    pub inverse_basis: [[f64; 3]; 3],
    pub determinant: f64,
    pub centroid: Vec3,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoverageReport {
    pub mode: VbapMode,
    pub real_speaker_count: usize,
    pub virtual_speaker_count: usize,
    pub pair_count: usize,
    pub triplet_count: usize,
    pub max_angular_gap_deg: f64,
    pub min_determinant_observed: f64,
    pub has_zenith_coverage: bool,
    pub has_nadir_coverage: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapMesh {
    pub mode: VbapMode,
    pub speakers: Vec<SpeakerNode>,
    pub real_speaker_count: usize,
    pub virtual_speaker_count: usize,
    pub pairs: Vec<SpeakerPair>,
    pub triplets: Vec<SpeakerTriplet>,
    pub virtual_additions: Vec<VirtualSpeakerSpec>,
    pub adjacency: BTreeMap<usize, BTreeSet<usize>>,
}

impl VbapMesh {
    pub fn coverage_report(&self) -> CoverageReport {
        let mut min_det = f64::INFINITY;
        let mut max_gap = 0.0_f64;
        if self.mode == VbapMode::TwoD {
            for pair in &self.pairs {
                if pair.determinant.abs() < min_det {
                    min_det = pair.determinant.abs();
                }
                if pair.span_deg > max_gap {
                    max_gap = pair.span_deg;
                }
            }
        } else {
            for triplet in &self.triplets {
                if triplet.determinant.abs() < min_det {
                    min_det = triplet.determinant.abs();
                }
            }
        }
        if !min_det.is_finite() {
            min_det = 0.0;
        }
        let mut has_zenith = false;
        let mut has_nadir = false;
        for spk in &self.speakers {
            if spk.elevation_deg >= 45.0 - 1e-6 {
                has_zenith = true;
            }
            if spk.elevation_deg <= -45.0 + 1e-6 {
                has_nadir = true;
            }
        }
        CoverageReport {
            mode: self.mode,
            real_speaker_count: self.real_speaker_count,
            virtual_speaker_count: self.virtual_speaker_count,
            pair_count: self.pairs.len(),
            triplet_count: self.triplets.len(),
            max_angular_gap_deg: max_gap,
            min_determinant_observed: min_det,
            has_zenith_coverage: has_zenith,
            has_nadir_coverage: has_nadir,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainResult {
    pub mode: VbapMode,
    pub source_direction: Vec3,
    pub selected_index: usize,
    pub active_speaker_ids: Vec<usize>,
    pub raw_gains: Vec<f64>,
    pub active_speaker_gains: Vec<f64>,
    pub all_gains: BTreeMap<usize, f64>,
    pub folded_real_gains: BTreeMap<usize, f64>,
    pub energy_norm: f64,
    pub amplitude_sum: f64,
    pub used_virtual_speaker: bool,
}

fn invert_2x2(a: Vec3, b: Vec3, min_det: f64) -> Result<([[f64; 2]; 2], f64), VbapError> {
    let det = a.x * b.y - b.x * a.y;
    if !det.is_finite() || det.abs() < min_det {
        return Err(VbapError::new(
            VbapErrorCode::SingularBasis,
            "二维扬声器基矩阵奇异或行列式过小",
        ));
    }
    let inv_det = 1.0 / det;
    let inv = [
        [b.y * inv_det, -b.x * inv_det],
        [-a.y * inv_det, a.x * inv_det],
    ];
    Ok((inv, det))
}

fn invert_3x3(
    c0: Vec3,
    c1: Vec3,
    c2: Vec3,
    min_det: f64,
) -> Result<([[f64; 3]; 3], f64), VbapError> {
    let det = c0.dot(c1.cross(c2));
    if !det.is_finite() || det.abs() < min_det {
        return Err(VbapError::new(
            VbapErrorCode::SingularBasis,
            "三维扬声器基矩阵奇异或行列式过小",
        ));
    }
    let inv_det = 1.0 / det;
    let r0 = c1.cross(c2).scale(inv_det);
    let r1 = c2.cross(c0).scale(inv_det);
    let r2 = c0.cross(c1).scale(inv_det);
    Ok((
        [[r0.x, r0.y, r0.z], [r1.x, r1.y, r1.z], [r2.x, r2.y, r2.z]],
        det,
    ))
}

fn validate_and_normalize_speakers(
    input: &[SpeakerNode],
    config: &VbapLayoutConfig,
) -> Result<Vec<SpeakerNode>, VbapError> {
    let mut seen_ids = BTreeSet::new();
    let mut out = Vec::with_capacity(input.len());
    for spk in input {
        if !seen_ids.insert(spk.id) {
            return Err(VbapError::new(
                VbapErrorCode::DuplicateSpeakerId,
                format!("检测到重复的扬声器编号: {}", spk.id),
            ));
        }
        let unit = if config.mode == VbapMode::TwoD {
            spk.position.project_xy_unit()?
        } else {
            spk.position.normalize()?
        };
        let (az, el) = unit.to_azimuth_elevation_deg()?;
        out.push(SpeakerNode {
            id: spk.id,
            label: spk.label.clone(),
            position: unit,
            azimuth_deg: az,
            elevation_deg: el,
            kind: spk.kind,
        });
    }
    let count = out.len();
    for i in 0..count {
        for j in (i + 1)..count {
            let sep = out[i].position.angle_deg(out[j].position)?;
            if sep < config.min_angular_separation_deg {
                return Err(VbapError::new(
                    VbapErrorCode::CoincidentSpeakers,
                    format!(
                        "扬声器 {} 与 {} 夹角过小 ({:.3} 度)",
                        out[i].id, out[j].id, sep
                    ),
                ));
            }
        }
    }
    Ok(out)
}

fn next_virtual_id(speakers: &[SpeakerNode]) -> usize {
    let mut max_id = 0_usize;
    for spk in speakers {
        if spk.id >= max_id {
            max_id = spk.id.saturating_add(1);
        }
    }
    max_id
}

fn normalize_angle_0_tau(rad: f64) -> f64 {
    let r = rad % TAU;
    if r < 0.0 { r + TAU } else { r }
}

fn complete_2d_virtual_speakers(
    speakers: &mut Vec<SpeakerNode>,
    config: &VbapLayoutConfig,
    additions: &mut Vec<VirtualSpeakerSpec>,
) -> Result<(), VbapError> {
    if !config.enable_virtual_completion || speakers.len() < 2 {
        return Ok(());
    }
    let mut guard = 0_usize;
    while guard < 16 {
        guard += 1;
        let mut order: Vec<(f64, usize)> = speakers
            .iter()
            .enumerate()
            .map(|(idx, s)| (normalize_angle_0_tau(s.position.x.atan2(s.position.y)), idx))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = order.len();
        let mut biggest_gap = 0.0_f64;
        let mut insert_az_rad = 0.0_f64;
        for i in 0..n {
            let a0 = order[i].0;
            let a1 = if i + 1 < n {
                order[i + 1].0
            } else {
                order[0].0 + TAU
            };
            let gap = a1 - a0;
            if gap > biggest_gap {
                biggest_gap = gap;
                insert_az_rad = a0 + 0.5 * gap;
            }
        }
        let gap_deg = biggest_gap.to_degrees();
        if gap_deg <= config.virtual_gap_threshold_deg {
            break;
        }
        let vid = next_virtual_id(speakers);
        let az_norm = normalize_angle_0_tau(insert_az_rad);
        let az_deg = if az_norm > PI {
            (az_norm - TAU).to_degrees()
        } else {
            az_norm.to_degrees()
        };
        let pos = Vec3::from_azimuth_elevation_deg(az_deg, 0.0)?;
        let label = format!("V2D_{vid}");
        let reason = format!("水平间隙 {gap_deg:.1} 度超过阈值，补齐虚拟扬声器");
        speakers.push(SpeakerNode {
            id: vid,
            label: label.clone(),
            position: pos,
            azimuth_deg: az_deg,
            elevation_deg: 0.0,
            kind: SpeakerKind::Virtual,
        });
        additions.push(VirtualSpeakerSpec {
            id: vid,
            label,
            position: pos,
            azimuth_deg: az_deg,
            elevation_deg: 0.0,
            reason,
        });
    }
    Ok(())
}

fn complete_3d_virtual_speakers(
    speakers: &mut Vec<SpeakerNode>,
    config: &VbapLayoutConfig,
    additions: &mut Vec<VirtualSpeakerSpec>,
) -> Result<(), VbapError> {
    if !config.enable_virtual_completion {
        return Ok(());
    }
    let has_upper = speakers
        .iter()
        .any(|s| s.elevation_deg >= config.virtual_elevation_threshold_deg - 1e-6);
    let has_lower = speakers
        .iter()
        .any(|s| s.elevation_deg <= -config.virtual_elevation_threshold_deg + 1e-6);
    if !has_upper {
        let vid = next_virtual_id(speakers);
        let pos = Vec3::new(0.0, 0.0, 1.0);
        let label = format!("V_ZENITH_{vid}");
        let reason = format!(
            "缺少仰角不低于 {:.1} 度的扬声器，补齐天顶虚拟扬声器",
            config.virtual_elevation_threshold_deg
        );
        speakers.push(SpeakerNode {
            id: vid,
            label: label.clone(),
            position: pos,
            azimuth_deg: 0.0,
            elevation_deg: 90.0,
            kind: SpeakerKind::Virtual,
        });
        additions.push(VirtualSpeakerSpec {
            id: vid,
            label,
            position: pos,
            azimuth_deg: 0.0,
            elevation_deg: 90.0,
            reason,
        });
    }
    if !has_lower {
        let vid = next_virtual_id(speakers);
        let pos = Vec3::new(0.0, 0.0, -1.0);
        let label = format!("V_NADIR_{vid}");
        let reason = format!(
            "缺少仰角不高于 -{:.1} 度的扬声器，补齐天底虚拟扬声器",
            config.virtual_elevation_threshold_deg
        );
        speakers.push(SpeakerNode {
            id: vid,
            label: label.clone(),
            position: pos,
            azimuth_deg: 0.0,
            elevation_deg: -90.0,
            kind: SpeakerKind::Virtual,
        });
        additions.push(VirtualSpeakerSpec {
            id: vid,
            label,
            position: pos,
            azimuth_deg: 0.0,
            elevation_deg: -90.0,
            reason,
        });
    }
    Ok(())
}

fn build_2d_pairs(
    speakers: &[SpeakerNode],
    config: &VbapLayoutConfig,
) -> Result<(Vec<SpeakerPair>, BTreeMap<usize, BTreeSet<usize>>), VbapError> {
    if speakers.len() < 2 {
        return Err(VbapError::new(
            VbapErrorCode::InsufficientSpeakers,
            "二维 VBAP 至少需要 2 个扬声器",
        ));
    }
    let mut order: Vec<(f64, usize)> = speakers
        .iter()
        .enumerate()
        .map(|(idx, s)| (normalize_angle_0_tau(s.position.x.atan2(s.position.y)), idx))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut pairs = Vec::new();
    let mut adjacency: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    let n = order.len();
    for i in 0..n {
        let idx_a = order[i].1;
        let idx_b = order[(i + 1) % n].1;
        let span = if i + 1 < n {
            (order[i + 1].0 - order[i].0).to_degrees()
        } else {
            (order[0].0 + TAU - order[i].0).to_degrees()
        };
        if let Ok((inv, det)) = invert_2x2(
            speakers[idx_a].position,
            speakers[idx_b].position,
            config.min_determinant,
        ) {
            pairs.push(SpeakerPair {
                speaker_indices: [idx_a, idx_b],
                inverse_basis: inv,
                determinant: det,
                span_deg: span,
            });
            let id_a = speakers[idx_a].id;
            let id_b = speakers[idx_b].id;
            adjacency.entry(id_a).or_default().insert(id_b);
            adjacency.entry(id_b).or_default().insert(id_a);
        }
    }
    if pairs.is_empty() {
        return Err(VbapError::new(
            VbapErrorCode::DegenerateLayout,
            "无法构建有效的二维扬声器配对",
        ));
    }
    Ok((pairs, adjacency))
}

fn build_3d_triplets(
    speakers: &[SpeakerNode],
    config: &VbapLayoutConfig,
) -> Result<(Vec<SpeakerTriplet>, BTreeMap<usize, BTreeSet<usize>>), VbapError> {
    if speakers.len() < 4 {
        return Err(VbapError::new(
            VbapErrorCode::InsufficientSpeakers,
            "三维 VBAP 凸包三角剖分至少需要 4 个非共面扬声器",
        ));
    }
    let n = speakers.len();
    let mut seen_keys: BTreeSet<[usize; 3]> = BTreeSet::new();
    let mut triplets = Vec::new();
    let mut adjacency: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();

    for i in 0..n {
        let p0 = speakers[i].position;
        for j in (i + 1)..n {
            let p1 = speakers[j].position;
            for k in (j + 1)..n {
                let p2 = speakers[k].position;
                let mut normal = p1.sub(p0).cross(p2.sub(p0));
                let norm_len = normal.norm();
                if norm_len <= config.min_determinant {
                    continue;
                }
                normal = normal.scale(1.0 / norm_len);
                let mut plane_d = normal.dot(p0);
                if plane_d < 0.0 {
                    normal = normal.scale(-1.0);
                    plane_d = -plane_d;
                }
                if plane_d <= config.hull_tolerance {
                    continue;
                }
                let mut on_hull = true;
                for (m, other) in speakers.iter().enumerate() {
                    if m == i || m == j || m == k {
                        continue;
                    }
                    if normal.dot(other.position) > plane_d + config.hull_tolerance {
                        on_hull = false;
                        break;
                    }
                }
                if !on_hull {
                    continue;
                }
                let key = [i, j, k];
                if !seen_keys.insert(key) {
                    continue;
                }
                let Ok((inv, det)) = invert_3x3(p0, p1, p2, config.min_determinant) else {
                    continue;
                };
                let centroid = p0.add(p1).add(p2).scale(1.0 / 3.0);
                triplets.push(SpeakerTriplet {
                    speaker_indices: key,
                    inverse_basis: inv,
                    determinant: det,
                    centroid,
                });
                let ids = [speakers[i].id, speakers[j].id, speakers[k].id];
                for a in 0..3 {
                    for b in 0..3 {
                        if a != b {
                            adjacency.entry(ids[a]).or_default().insert(ids[b]);
                        }
                    }
                }
            }
        }
    }
    if triplets.is_empty() {
        return Err(VbapError::new(
            VbapErrorCode::DegenerateLayout,
            "扬声器布局退化，无法构建三维三角网格",
        ));
    }
    Ok((triplets, adjacency))
}

pub fn build_vbap_mesh(
    speakers: &[SpeakerNode],
    config: &VbapLayoutConfig,
) -> Result<VbapMesh, VbapError> {
    config.validate()?;
    let mut normalized = validate_and_normalize_speakers(speakers, config)?;
    let real_count = normalized
        .iter()
        .filter(|s| s.kind == SpeakerKind::Real)
        .count();
    let mut virtual_additions = Vec::new();
    match config.mode {
        VbapMode::TwoD => {
            complete_2d_virtual_speakers(&mut normalized, config, &mut virtual_additions)?;
            let (pairs, adjacency) = build_2d_pairs(&normalized, config)?;
            let virtual_count = normalized
                .iter()
                .filter(|s| s.kind == SpeakerKind::Virtual)
                .count();
            Ok(VbapMesh {
                mode: VbapMode::TwoD,
                speakers: normalized,
                real_speaker_count: real_count,
                virtual_speaker_count: virtual_count,
                pairs,
                triplets: Vec::new(),
                virtual_additions,
                adjacency,
            })
        }
        VbapMode::ThreeD => {
            complete_3d_virtual_speakers(&mut normalized, config, &mut virtual_additions)?;
            let (triplets, adjacency) = build_3d_triplets(&normalized, config)?;
            let virtual_count = normalized
                .iter()
                .filter(|s| s.kind == SpeakerKind::Virtual)
                .count();
            Ok(VbapMesh {
                mode: VbapMode::ThreeD,
                speakers: normalized,
                real_speaker_count: real_count,
                virtual_speaker_count: virtual_count,
                pairs: Vec::new(),
                triplets,
                virtual_additions,
                adjacency,
            })
        }
    }
}

pub fn normalize_non_negative_gains(
    raw: &[f64],
    zero_epsilon: f64,
    constant_power: bool,
) -> Result<(Vec<f64>, f64, f64), VbapError> {
    if raw.is_empty() {
        return Err(VbapError::new(
            VbapErrorCode::InvalidParameter,
            "增益向量不能为空",
        ));
    }
    if !zero_epsilon.is_finite() || zero_epsilon < 0.0 {
        return Err(VbapError::new(
            VbapErrorCode::InvalidParameter,
            "增益零值容差必须为非负有限数",
        ));
    }
    let mut clamped = Vec::with_capacity(raw.len());
    for &g in raw {
        if !g.is_finite() {
            return Err(VbapError::new(
                VbapErrorCode::InvalidParameter,
                "增益值包含非有限浮点数",
            ));
        }
        if g < -zero_epsilon {
            return Err(VbapError::new(
                VbapErrorCode::NoValidPairOrTriplet,
                "候选三角或配对产生了负增益",
            ));
        }
        if g <= zero_epsilon {
            clamped.push(0.0);
        } else {
            clamped.push(g);
        }
    }
    let norm = if constant_power {
        clamped.iter().map(|g| g * g).sum::<f64>().sqrt()
    } else {
        clamped.iter().sum::<f64>()
    };
    if !norm.is_finite() || norm <= zero_epsilon {
        return Err(VbapError::new(
            VbapErrorCode::NoValidPairOrTriplet,
            "归一化增益范数过小",
        ));
    }
    let normalized: Vec<f64> = clamped.iter().map(|g| g / norm).collect();
    let energy_norm = normalized.iter().map(|g| g * g).sum::<f64>().sqrt();
    let amplitude_sum = normalized.iter().sum::<f64>();
    Ok((normalized, energy_norm, amplitude_sum))
}

pub fn fold_virtual_gains_to_real(
    mesh: &VbapMesh,
    active_gains: &BTreeMap<usize, f64>,
    zero_epsilon: f64,
    constant_power: bool,
) -> Result<BTreeMap<usize, f64>, VbapError> {
    let mut kind_map: BTreeMap<usize, SpeakerKind> = BTreeMap::new();
    for spk in &mesh.speakers {
        kind_map.insert(spk.id, spk.kind);
    }
    let mut accum: BTreeMap<usize, f64> = BTreeMap::new();
    for (&id, &gain) in active_gains {
        if !gain.is_finite() || gain <= zero_epsilon {
            continue;
        }
        let kind = match kind_map.get(&id) {
            Some(k) => *k,
            None => continue,
        };
        if kind == SpeakerKind::Real {
            *accum.entry(id).or_insert(0.0) += gain;
        } else if let Some(neighbors) = mesh.adjacency.get(&id) {
            let real_neighbors: Vec<usize> = neighbors
                .iter()
                .copied()
                .filter(|nid| matches!(kind_map.get(nid), Some(SpeakerKind::Real)))
                .collect();
            if !real_neighbors.is_empty() {
                let share = gain / (real_neighbors.len() as f64);
                for nid in real_neighbors {
                    *accum.entry(nid).or_insert(0.0) += share;
                }
            }
        }
    }
    if accum.is_empty() {
        return Ok(BTreeMap::new());
    }
    let keys: Vec<usize> = accum.keys().copied().collect();
    let vals: Vec<f64> = accum.values().copied().collect();
    let (normed, _, _) = normalize_non_negative_gains(&vals, zero_epsilon, constant_power)?;
    let mut result = BTreeMap::new();
    for (k, v) in keys.into_iter().zip(normed.into_iter()) {
        if v > zero_epsilon {
            result.insert(k, v);
        }
    }
    Ok(result)
}

pub fn compute_vbap_gains(
    mesh: &VbapMesh,
    source_direction: Vec3,
    config: &VbapLayoutConfig,
) -> Result<GainResult, VbapError> {
    config.validate()?;
    match mesh.mode {
        VbapMode::TwoD => {
            let dir = source_direction.project_xy_unit()?;
            let mut best_min = f64::NEG_INFINITY;
            let mut best_idx = None;
            let mut best_raw = [0.0_f64; 2];
            for (idx, pair) in mesh.pairs.iter().enumerate() {
                let g0 = pair.inverse_basis[0][0] * dir.x + pair.inverse_basis[0][1] * dir.y;
                let g1 = pair.inverse_basis[1][0] * dir.x + pair.inverse_basis[1][1] * dir.y;
                let min_g = g0.min(g1);
                if min_g >= -config.gain_zero_epsilon && min_g > best_min {
                    best_min = min_g;
                    best_idx = Some(idx);
                    best_raw = [g0, g1];
                }
            }
            let Some(selected_index) = best_idx else {
                return Err(VbapError::new(
                    VbapErrorCode::NoValidPairOrTriplet,
                    "未找到覆盖目标方向的二维扬声器配对",
                ));
            };
            let pair = &mesh.pairs[selected_index];
            let (normed, energy_norm, amplitude_sum) = normalize_non_negative_gains(
                &best_raw,
                config.gain_zero_epsilon,
                config.constant_power_normalize,
            )?;
            let mut ids = Vec::with_capacity(2);
            let mut all_gains = BTreeMap::new();
            let mut used_virtual = false;
            for (slot, &spk_idx) in pair.speaker_indices.iter().enumerate() {
                let spk = &mesh.speakers[spk_idx];
                ids.push(spk.id);
                if normed[slot] > config.gain_zero_epsilon {
                    all_gains.insert(spk.id, normed[slot]);
                    if spk.kind == SpeakerKind::Virtual {
                        used_virtual = true;
                    }
                }
            }
            let folded_real_gains = fold_virtual_gains_to_real(
                mesh,
                &all_gains,
                config.gain_zero_epsilon,
                config.constant_power_normalize,
            )?;
            Ok(GainResult {
                mode: VbapMode::TwoD,
                source_direction: dir,
                selected_index,
                active_speaker_ids: ids,
                raw_gains: best_raw.to_vec(),
                active_speaker_gains: normed,
                all_gains,
                folded_real_gains,
                energy_norm,
                amplitude_sum,
                used_virtual_speaker: used_virtual,
            })
        }
        VbapMode::ThreeD => {
            let dir = source_direction.normalize()?;
            let mut best_min = f64::NEG_INFINITY;
            let mut best_idx = None;
            let mut best_raw = [0.0_f64; 3];
            for (idx, triplet) in mesh.triplets.iter().enumerate() {
                let m = &triplet.inverse_basis;
                let g0 = m[0][0] * dir.x + m[0][1] * dir.y + m[0][2] * dir.z;
                let g1 = m[1][0] * dir.x + m[1][1] * dir.y + m[1][2] * dir.z;
                let g2 = m[2][0] * dir.x + m[2][1] * dir.y + m[2][2] * dir.z;
                let min_g = g0.min(g1).min(g2);
                if min_g >= -config.gain_zero_epsilon && min_g > best_min {
                    best_min = min_g;
                    best_idx = Some(idx);
                    best_raw = [g0, g1, g2];
                }
            }
            let Some(selected_index) = best_idx else {
                return Err(VbapError::new(
                    VbapErrorCode::NoValidPairOrTriplet,
                    "未找到覆盖目标方向的三维扬声器三角组",
                ));
            };
            let triplet = &mesh.triplets[selected_index];
            let (normed, energy_norm, amplitude_sum) = normalize_non_negative_gains(
                &best_raw,
                config.gain_zero_epsilon,
                config.constant_power_normalize,
            )?;
            let mut ids = Vec::with_capacity(3);
            let mut all_gains = BTreeMap::new();
            let mut used_virtual = false;
            for (slot, &spk_idx) in triplet.speaker_indices.iter().enumerate() {
                let spk = &mesh.speakers[spk_idx];
                ids.push(spk.id);
                if normed[slot] > config.gain_zero_epsilon {
                    all_gains.insert(spk.id, normed[slot]);
                    if spk.kind == SpeakerKind::Virtual {
                        used_virtual = true;
                    }
                }
            }
            let folded_real_gains = fold_virtual_gains_to_real(
                mesh,
                &all_gains,
                config.gain_zero_epsilon,
                config.constant_power_normalize,
            )?;
            Ok(GainResult {
                mode: VbapMode::ThreeD,
                source_direction: dir,
                selected_index,
                active_speaker_ids: ids,
                raw_gains: best_raw.to_vec(),
                active_speaker_gains: normed,
                all_gains,
                folded_real_gains,
                energy_norm,
                amplitude_sum,
                used_virtual_speaker: used_virtual,
            })
        }
    }
}

#[cfg(test)]
mod tests;
