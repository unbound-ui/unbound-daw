use std::collections::BTreeSet;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_MIN_DETERMINANT: f64 = 1.0e-6;
const GAIN_TOLERANCE: f64 = -1.0e-6;
const MAX_SPREAD_ANGLE_DEG: f64 = 180.0;
const DUPLICATE_DIRECTION_COS: f64 = 0.999_999_5;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum VbapError {
    InvalidFiniteValue(&'static str),
    ZeroLengthVector(&'static str),
    InvalidThreshold(f64),
    InsufficientSpeakers {
        required: usize,
        actual: usize,
    },
    DuplicateSpeakerId(u32),
    DuplicateSpeakerDirection {
        first: u32,
        second: u32,
    },
    InvalidSpeakerIndex {
        index: usize,
        count: usize,
    },
    InvalidArcSpan {
        first: u32,
        second: u32,
        span_deg: f64,
    },
    InvalidTriangleIndices(usize, usize, usize),
    DegenerateMatrix2d {
        first: u32,
        second: u32,
        determinant: f64,
    },
    DegenerateMatrix3d {
        first: u32,
        second: u32,
        third: u32,
        determinant: f64,
    },
    NoActiveBasis,
    SpreadOutOfRange(f64),
    InvalidSpreadSamples(usize),
    EnergyNormalizationFailed(f64),
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFiniteValue(field) => {
                write!(f, "参数 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::ZeroLengthVector(field) => {
                write!(f, "方向向量 {field} 长度为零，无法归一化")
            }
            Self::InvalidThreshold(value) => {
                write!(f, "行列式退化阈值无效：{value}，必须为有限正数")
            }
            Self::InsufficientSpeakers { required, actual } => {
                write!(
                    f,
                    "扬声器数量不足：至少需要 {required} 个，实际为 {actual} 个"
                )
            }
            Self::DuplicateSpeakerId(id) => {
                write!(f, "检测到重复的扬声器编号：{id}")
            }
            Self::DuplicateSpeakerDirection { first, second } => {
                write!(f, "扬声器 {first} 与 {second} 方向重合或近似重合")
            }
            Self::InvalidSpeakerIndex { index, count } => {
                write!(f, "扬声器索引越界：{index}，有效范围为 0..{count}")
            }
            Self::InvalidArcSpan {
                first,
                second,
                span_deg,
            } => {
                write!(
                    f,
                    "扬声器弧段 ({first}, {second}) 张角无效：{span_deg:.4} 度，需满足 (0, 180)"
                )
            }
            Self::InvalidTriangleIndices(a, b, c) => {
                write!(f, "球面三角面顶点索引存在重复：({a}, {b}, {c})")
            }
            Self::DegenerateMatrix2d {
                first,
                second,
                determinant,
            } => {
                write!(
                    f,
                    "二维基矩阵退化：扬声器 ({first}, {second}) 行列式为 {determinant:.6e}"
                )
            }
            Self::DegenerateMatrix3d {
                first,
                second,
                third,
                determinant,
            } => {
                write!(
                    f,
                    "三维基矩阵退化：扬声器 ({first}, {second}, {third}) 行列式为 {determinant:.6e}"
                )
            }
            Self::NoActiveBasis => write!(f, "未找到可覆盖目标方向的有效扬声器基"),
            Self::SpreadOutOfRange(angle) => {
                write!(f, "扩展声源分散角超出有效范围：{angle} 度，需位于 [0, 180]")
            }
            Self::InvalidSpreadSamples(count) => {
                write!(f, "扩展声源采样数量无效：{count}，至少需要 1 个采样方向")
            }
            Self::EnergyNormalizationFailed(energy) => {
                write!(f, "增益能量归一化失败：原始能量平方和为 {energy}")
            }
        }
    }
}

impl Error for VbapError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction2d {
    pub x: f64,
    pub y: f64,
}

impl Direction2d {
    pub fn new(x: f64, y: f64) -> Result<Self, VbapError> {
        if !x.is_finite() || !y.is_finite() {
            return Err(VbapError::InvalidFiniteValue("二维方向分量"));
        }
        Self { x, y }.normalize()
    }

    pub fn from_azimuth_deg(azimuth_deg: f64) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() {
            return Err(VbapError::InvalidFiniteValue("方位角"));
        }
        let rad = azimuth_deg * PI / 180.0;
        Ok(Self {
            x: clean_zero(rad.sin()),
            y: clean_zero(rad.cos()),
        })
    }

    pub fn normalize(self) -> Result<Self, VbapError> {
        let len = (self.x * self.x + self.y * self.y).sqrt();
        if !len.is_finite() || len <= 1.0e-12 {
            return Err(VbapError::ZeroLengthVector("二维方向"));
        }
        Ok(Self {
            x: clean_zero(self.x / len),
            y: clean_zero(self.y / len),
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    pub fn det(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    pub fn azimuth_deg(self) -> f64 {
        clean_zero(self.x.atan2(self.y) * 180.0 / PI)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Direction3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Direction3d {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, VbapError> {
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(VbapError::InvalidFiniteValue("三维方向分量"));
        }
        Self { x, y, z }.normalize()
    }

    pub fn from_spherical_deg(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() {
            return Err(VbapError::InvalidFiniteValue("球面角度"));
        }
        let az = azimuth_deg * PI / 180.0;
        let el = elevation_deg * PI / 180.0;
        let cos_el = el.cos();
        Ok(Self {
            x: clean_zero(az.sin() * cos_el),
            y: clean_zero(az.cos() * cos_el),
            z: clean_zero(el.sin()),
        })
    }

    pub fn normalize(self) -> Result<Self, VbapError> {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if !len.is_finite() || len <= 1.0e-12 {
            return Err(VbapError::ZeroLengthVector("三维方向"));
        }
        Ok(Self {
            x: clean_zero(self.x / len),
            y: clean_zero(self.y / len),
            z: clean_zero(self.z / len),
        })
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

    pub fn azimuth_deg(self) -> f64 {
        clean_zero(self.x.atan2(self.y) * 180.0 / PI)
    }

    pub fn elevation_deg(self) -> f64 {
        let clamped_z = self.z.clamp(-1.0, 1.0);
        clean_zero(clamped_z.asin() * 180.0 / PI)
    }

    pub fn tangent_basis(self) -> Result<(Self, Self), VbapError> {
        let reference = if self.z.abs() < 0.9 {
            Self {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            }
        } else {
            Self {
                x: 0.0,
                y: 1.0,
                z: 0.0,
            }
        };
        let u = reference.cross(self).normalize()?;
        let v = self.cross(u).normalize()?;
        Ok((u, v))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speaker2d {
    pub id: u32,
    pub direction: Direction2d,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Speaker3d {
    pub id: u32,
    pub direction: Direction3d,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerArc2d {
    pub first: usize,
    pub second: usize,
    pub span_deg: f64,
    pub inv_basis: [[f64; 2]; 2],
    pub determinant: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerTriangle3d {
    pub vertices: [usize; 3],
    pub inv_basis: [[f64; 3]; 3],
    pub determinant: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpreadConfig {
    pub spread_angle_deg: f64,
    pub sample_count: usize,
}

impl SpreadConfig {
    pub fn new(spread_angle_deg: f64, sample_count: usize) -> Result<Self, VbapError> {
        if !spread_angle_deg.is_finite() {
            return Err(VbapError::InvalidFiniteValue("分散角"));
        }
        if !(0.0..=MAX_SPREAD_ANGLE_DEG).contains(&spread_angle_deg) {
            return Err(VbapError::SpreadOutOfRange(spread_angle_deg));
        }
        if sample_count == 0 {
            return Err(VbapError::InvalidSpreadSamples(sample_count));
        }
        Ok(Self {
            spread_angle_deg: clean_zero(spread_angle_deg),
            sample_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainEntry {
    pub speaker_id: u32,
    pub gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PanSolution {
    pub gains: Vec<GainEntry>,
    pub energy: f64,
    pub active_basis_count: usize,
    pub spread_angle_deg: f64,
    pub used_fallback: bool,
}

#[derive(Debug, Clone)]
pub struct VbapLayout2d {
    speakers: Vec<Speaker2d>,
    arcs: Vec<SpeakerArc2d>,
    min_determinant: f64,
}

impl VbapLayout2d {
    pub fn from_speakers(speakers: Vec<Speaker2d>) -> Result<Self, VbapError> {
        Self::from_speakers_with_threshold(speakers, DEFAULT_MIN_DETERMINANT)
    }

    pub fn from_speakers_with_threshold(
        speakers: Vec<Speaker2d>,
        min_determinant: f64,
    ) -> Result<Self, VbapError> {
        validate_threshold(min_determinant)?;
        let normalized = validate_speakers_2d(speakers)?;
        let mut sorted_indices: Vec<usize> = (0..normalized.len()).collect();
        sorted_indices.sort_by(|a, b| {
            let az_a = normalized[*a].direction.azimuth_deg();
            let az_b = normalized[*b].direction.azimuth_deg();
            az_a.total_cmp(&az_b)
                .then_with(|| normalized[*a].id.cmp(&normalized[*b].id))
        });

        let mut arc_pairs = Vec::new();
        for idx in 0..sorted_indices.len() {
            let first = sorted_indices[idx];
            let second = sorted_indices[(idx + 1) % sorted_indices.len()];
            let dot = normalized[first]
                .direction
                .dot(normalized[second].direction)
                .clamp(-1.0, 1.0);
            let span_deg = dot.acos() * 180.0 / PI;
            if span_deg > 0.0 && span_deg < 180.0 {
                arc_pairs.push([first, second]);
            }
        }
        Self::build(normalized, arc_pairs, min_determinant)
    }

    pub fn from_speakers_with_arcs(
        speakers: Vec<Speaker2d>,
        arc_pairs: Vec<[usize; 2]>,
        min_determinant: f64,
    ) -> Result<Self, VbapError> {
        validate_threshold(min_determinant)?;
        let normalized = validate_speakers_2d(speakers)?;
        Self::build(normalized, arc_pairs, min_determinant)
    }

    fn build(
        speakers: Vec<Speaker2d>,
        arc_pairs: Vec<[usize; 2]>,
        min_determinant: f64,
    ) -> Result<Self, VbapError> {
        if arc_pairs.is_empty() {
            return Err(VbapError::NoActiveBasis);
        }
        let count = speakers.len();
        let mut arcs = Vec::with_capacity(arc_pairs.len());
        for [first, second] in arc_pairs {
            if first >= count {
                return Err(VbapError::InvalidSpeakerIndex {
                    index: first,
                    count,
                });
            }
            if second >= count {
                return Err(VbapError::InvalidSpeakerIndex {
                    index: second,
                    count,
                });
            }
            let s1 = speakers[first];
            let s2 = speakers[second];
            if s1.id == s2.id {
                return Err(VbapError::InvalidArcSpan {
                    first: s1.id,
                    second: s2.id,
                    span_deg: 0.0,
                });
            }
            let dot = s1.direction.dot(s2.direction).clamp(-1.0, 1.0);
            let span_deg = dot.acos() * 180.0 / PI;
            if !(span_deg > 0.0 && span_deg < 180.0) {
                return Err(VbapError::InvalidArcSpan {
                    first: s1.id,
                    second: s2.id,
                    span_deg,
                });
            }
            let basis = [
                [s1.direction.x, s2.direction.x],
                [s1.direction.y, s2.direction.y],
            ];
            let det = basis[0][0] * basis[1][1] - basis[0][1] * basis[1][0];
            let Some((inv_basis, determinant)) = invert_matrix_2x2(basis, min_determinant) else {
                return Err(VbapError::DegenerateMatrix2d {
                    first: s1.id,
                    second: s2.id,
                    determinant: det,
                });
            };
            arcs.push(SpeakerArc2d {
                first,
                second,
                span_deg,
                inv_basis,
                determinant,
            });
        }
        Ok(Self {
            speakers,
            arcs,
            min_determinant,
        })
    }

    pub fn speakers(&self) -> &[Speaker2d] {
        &self.speakers
    }

    pub fn arcs(&self) -> &[SpeakerArc2d] {
        &self.arcs
    }

    pub fn min_determinant(&self) -> f64 {
        self.min_determinant
    }

    pub fn pan(
        &self,
        target: Direction2d,
        spread: Option<SpreadConfig>,
    ) -> Result<PanSolution, VbapError> {
        let dir = target.normalize()?;
        let (samples, spread_angle_deg) = match spread {
            Some(cfg) => (map_spread_directions_2d(dir, cfg)?, cfg.spread_angle_deg),
            None => (vec![dir], 0.0),
        };

        let mut accum = vec![0.0_f64; self.speakers.len()];
        let mut active_basis_count = 0_usize;
        let mut used_fallback = false;

        for sample in samples {
            let (weights, fallback) = self.solve_single_direction(sample)?;
            if fallback {
                used_fallback = true;
            } else {
                active_basis_count += 1;
            }
            for (idx, w) in weights {
                accum[idx] += w;
            }
        }

        finalize_solution(
            &self.speakers,
            &mut accum,
            active_basis_count,
            spread_angle_deg,
            used_fallback,
        )
    }

    fn solve_single_direction(
        &self,
        target: Direction2d,
    ) -> Result<(Vec<(usize, f64)>, bool), VbapError> {
        let mut best: Option<(f64, usize, usize, f64, f64)> = None;
        for arc in &self.arcs {
            let g0 = arc.inv_basis[0][0] * target.x + arc.inv_basis[0][1] * target.y;
            let g1 = arc.inv_basis[1][0] * target.x + arc.inv_basis[1][1] * target.y;
            if g0.is_finite() && g1.is_finite() && g0 >= GAIN_TOLERANCE && g1 >= GAIN_TOLERANCE {
                let c0 = g0.max(0.0);
                let c1 = g1.max(0.0);
                let min_g = c0.min(c1);
                let replace = match best {
                    None => true,
                    Some((best_min, _, _, _, _)) => min_g > best_min,
                };
                if replace {
                    best = Some((min_g, arc.first, arc.second, c0, c1));
                }
            }
        }

        if let Some((_, first, second, c0, c1)) = best {
            let mut local = [c0, c1];
            let _ = normalize_gains_l2(&mut local)?;
            return Ok((vec![(first, local[0]), (second, local[1])], false));
        }

        let Some((nearest_idx, _)) = self
            .speakers
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.direction.dot(target)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        else {
            return Err(VbapError::NoActiveBasis);
        };
        Ok((vec![(nearest_idx, 1.0)], true))
    }
}

#[derive(Debug, Clone)]
pub struct VbapLayout3d {
    speakers: Vec<Speaker3d>,
    triangles: Vec<SpeakerTriangle3d>,
    min_determinant: f64,
}

impl VbapLayout3d {
    pub fn from_speakers_and_triangles(
        speakers: Vec<Speaker3d>,
        triangle_indices: Vec<[usize; 3]>,
    ) -> Result<Self, VbapError> {
        Self::from_speakers_and_triangles_with_threshold(
            speakers,
            triangle_indices,
            DEFAULT_MIN_DETERMINANT,
        )
    }

    pub fn from_speakers_and_triangles_with_threshold(
        speakers: Vec<Speaker3d>,
        triangle_indices: Vec<[usize; 3]>,
        min_determinant: f64,
    ) -> Result<Self, VbapError> {
        validate_threshold(min_determinant)?;
        let normalized = validate_speakers_3d(speakers)?;
        if triangle_indices.is_empty() {
            return Err(VbapError::NoActiveBasis);
        }
        let count = normalized.len();
        let mut triangles = Vec::with_capacity(triangle_indices.len());
        for [a, b, c] in triangle_indices {
            if a >= count {
                return Err(VbapError::InvalidSpeakerIndex { index: a, count });
            }
            if b >= count {
                return Err(VbapError::InvalidSpeakerIndex { index: b, count });
            }
            if c >= count {
                return Err(VbapError::InvalidSpeakerIndex { index: c, count });
            }
            if a == b || b == c || a == c {
                return Err(VbapError::InvalidTriangleIndices(a, b, c));
            }
            let s0 = normalized[a];
            let s1 = normalized[b];
            let s2 = normalized[c];
            let basis = [
                [s0.direction.x, s1.direction.x, s2.direction.x],
                [s0.direction.y, s1.direction.y, s2.direction.y],
                [s0.direction.z, s1.direction.z, s2.direction.z],
            ];
            let det = determinant_3x3(basis);
            let Some((inv_basis, determinant)) = invert_matrix_3x3(basis, min_determinant) else {
                return Err(VbapError::DegenerateMatrix3d {
                    first: s0.id,
                    second: s1.id,
                    third: s2.id,
                    determinant: det,
                });
            };
            triangles.push(SpeakerTriangle3d {
                vertices: [a, b, c],
                inv_basis,
                determinant,
            });
        }
        Ok(Self {
            speakers: normalized,
            triangles,
            min_determinant,
        })
    }

    pub fn speakers(&self) -> &[Speaker3d] {
        &self.speakers
    }

    pub fn triangles(&self) -> &[SpeakerTriangle3d] {
        &self.triangles
    }

    pub fn min_determinant(&self) -> f64 {
        self.min_determinant
    }

    pub fn pan(
        &self,
        target: Direction3d,
        spread: Option<SpreadConfig>,
    ) -> Result<PanSolution, VbapError> {
        let dir = target.normalize()?;
        let (samples, spread_angle_deg) = match spread {
            Some(cfg) => (map_spread_directions_3d(dir, cfg)?, cfg.spread_angle_deg),
            None => (vec![dir], 0.0),
        };

        let mut accum = vec![0.0_f64; self.speakers.len()];
        let mut active_basis_count = 0_usize;
        let mut used_fallback = false;

        for sample in samples {
            let (weights, fallback) = self.solve_single_direction(sample)?;
            if fallback {
                used_fallback = true;
            } else {
                active_basis_count += 1;
            }
            for (idx, w) in weights {
                accum[idx] += w;
            }
        }

        let mut entries = Vec::new();
        let energy_norm = normalize_gains_l2(&mut accum)?;
        for (idx, gain) in accum.into_iter().enumerate() {
            if gain > 0.0 {
                entries.push(GainEntry {
                    speaker_id: self.speakers[idx].id,
                    gain: clean_zero(gain),
                });
            }
        }
        entries.sort_by_key(|entry| entry.speaker_id);
        let energy = compute_energy(&entries);
        if !energy_norm.is_finite() || energy <= 0.0 {
            return Err(VbapError::EnergyNormalizationFailed(energy));
        }

        Ok(PanSolution {
            gains: entries,
            energy,
            active_basis_count,
            spread_angle_deg,
            used_fallback,
        })
    }

    fn solve_single_direction(
        &self,
        target: Direction3d,
    ) -> Result<(Vec<(usize, f64)>, bool), VbapError> {
        let mut best: Option<(f64, [usize; 3], [f64; 3])> = None;
        for tri in &self.triangles {
            let g0 = tri.inv_basis[0][0] * target.x
                + tri.inv_basis[0][1] * target.y
                + tri.inv_basis[0][2] * target.z;
            let g1 = tri.inv_basis[1][0] * target.x
                + tri.inv_basis[1][1] * target.y
                + tri.inv_basis[1][2] * target.z;
            let g2 = tri.inv_basis[2][0] * target.x
                + tri.inv_basis[2][1] * target.y
                + tri.inv_basis[2][2] * target.z;
            if g0.is_finite()
                && g1.is_finite()
                && g2.is_finite()
                && g0 >= GAIN_TOLERANCE
                && g1 >= GAIN_TOLERANCE
                && g2 >= GAIN_TOLERANCE
            {
                let c0 = g0.max(0.0);
                let c1 = g1.max(0.0);
                let c2 = g2.max(0.0);
                let min_g = c0.min(c1).min(c2);
                let replace = match best {
                    None => true,
                    Some((best_min, _, _)) => min_g > best_min,
                };
                if replace {
                    best = Some((min_g, tri.vertices, [c0, c1, c2]));
                }
            }
        }

        if let Some((_, verts, mut local)) = best {
            let _ = normalize_gains_l2(&mut local)?;
            return Ok((
                vec![
                    (verts[0], local[0]),
                    (verts[1], local[1]),
                    (verts[2], local[2]),
                ],
                false,
            ));
        }

        let Some((nearest_idx, _)) = self
            .speakers
            .iter()
            .enumerate()
            .map(|(i, s)| (i, s.direction.dot(target)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        else {
            return Err(VbapError::NoActiveBasis);
        };
        Ok((vec![(nearest_idx, 1.0)], true))
    }
}

pub fn invert_matrix_2x2(m: [[f64; 2]; 2], min_det: f64) -> Option<([[f64; 2]; 2], f64)> {
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if !det.is_finite() || det.abs() < min_det {
        return None;
    }
    let inv = [
        [clean_zero(m[1][1] / det), clean_zero(-m[0][1] / det)],
        [clean_zero(-m[1][0] / det), clean_zero(m[0][0] / det)],
    ];
    Some((inv, det))
}

pub fn determinant_3x3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

pub fn invert_matrix_3x3(m: [[f64; 3]; 3], min_det: f64) -> Option<([[f64; 3]; 3], f64)> {
    let det = determinant_3x3(m);
    if !det.is_finite() || det.abs() < min_det {
        return None;
    }
    let inv = [
        [
            clean_zero((m[1][1] * m[2][2] - m[1][2] * m[2][1]) / det),
            clean_zero((m[0][2] * m[2][1] - m[0][1] * m[2][2]) / det),
            clean_zero((m[0][1] * m[1][2] - m[0][2] * m[1][1]) / det),
        ],
        [
            clean_zero((m[1][2] * m[2][0] - m[1][0] * m[2][2]) / det),
            clean_zero((m[0][0] * m[2][2] - m[0][2] * m[2][0]) / det),
            clean_zero((m[0][2] * m[1][0] - m[0][0] * m[1][2]) / det),
        ],
        [
            clean_zero((m[1][0] * m[2][1] - m[1][1] * m[2][0]) / det),
            clean_zero((m[0][1] * m[2][0] - m[0][0] * m[2][1]) / det),
            clean_zero((m[0][0] * m[1][1] - m[0][1] * m[1][0]) / det),
        ],
    ];
    Some((inv, det))
}

pub fn normalize_gains_l2(gains: &mut [f64]) -> Result<f64, VbapError> {
    let mut energy = 0.0_f64;
    for g in gains.iter() {
        if !g.is_finite() {
            return Err(VbapError::InvalidFiniteValue("扬声器增益"));
        }
        energy += g * g;
    }
    if !energy.is_finite() || energy <= 1.0e-18 {
        return Err(VbapError::EnergyNormalizationFailed(energy));
    }
    let inv_norm = 1.0 / energy.sqrt();
    for g in gains.iter_mut() {
        *g = clean_zero(*g * inv_norm);
    }
    Ok(energy)
}

pub fn map_spread_directions_2d(
    center: Direction2d,
    config: SpreadConfig,
) -> Result<Vec<Direction2d>, VbapError> {
    let normalized = center.normalize()?;
    if config.sample_count == 0 {
        return Err(VbapError::InvalidSpreadSamples(config.sample_count));
    }
    if !config.spread_angle_deg.is_finite() {
        return Err(VbapError::InvalidFiniteValue("分散角"));
    }
    if !(0.0..=MAX_SPREAD_ANGLE_DEG).contains(&config.spread_angle_deg) {
        return Err(VbapError::SpreadOutOfRange(config.spread_angle_deg));
    }
    if config.sample_count == 1 || config.spread_angle_deg == 0.0 {
        return Ok(vec![normalized]);
    }
    let base_az = normalized.azimuth_deg();
    let half_span = config.spread_angle_deg * 0.5;
    let mut out = Vec::with_capacity(config.sample_count);
    for idx in 0..config.sample_count {
        let ratio = (idx as f64) / ((config.sample_count - 1) as f64);
        let offset = -half_span + ratio * config.spread_angle_deg;
        out.push(Direction2d::from_azimuth_deg(base_az + offset)?);
    }
    Ok(out)
}

pub fn map_spread_directions_3d(
    center: Direction3d,
    config: SpreadConfig,
) -> Result<Vec<Direction3d>, VbapError> {
    let normalized = center.normalize()?;
    if config.sample_count == 0 {
        return Err(VbapError::InvalidSpreadSamples(config.sample_count));
    }
    if !config.spread_angle_deg.is_finite() {
        return Err(VbapError::InvalidFiniteValue("分散角"));
    }
    if !(0.0..=MAX_SPREAD_ANGLE_DEG).contains(&config.spread_angle_deg) {
        return Err(VbapError::SpreadOutOfRange(config.spread_angle_deg));
    }
    if config.sample_count == 1 || config.spread_angle_deg == 0.0 {
        return Ok(vec![normalized]);
    }
    let (u, v) = normalized.tangent_basis()?;
    let half_rad = (config.spread_angle_deg * 0.5) * PI / 180.0;
    let cos_r = half_rad.cos();
    let sin_r = half_rad.sin();
    let ring_count = config.sample_count - 1;
    let mut out = Vec::with_capacity(config.sample_count);
    out.push(normalized);
    for idx in 0..ring_count {
        let theta = 2.0 * PI * (idx as f64) / (ring_count as f64);
        let ct = theta.cos();
        let st = theta.sin();
        let x = normalized.x * cos_r + (u.x * ct + v.x * st) * sin_r;
        let y = normalized.y * cos_r + (u.y * ct + v.y * st) * sin_r;
        let z = normalized.z * cos_r + (u.z * ct + v.z * st) * sin_r;
        out.push(Direction3d::new(x, y, z)?);
    }
    Ok(out)
}

pub fn compute_energy(gains: &[GainEntry]) -> f64 {
    gains.iter().map(|entry| entry.gain * entry.gain).sum()
}

pub fn fingerprint_solution(solution: &PanSolution) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update(hash, &(solution.gains.len() as u64).to_le_bytes());
    for entry in &solution.gains {
        hash = fnv_update(hash, &entry.speaker_id.to_le_bytes());
        hash = fnv_update(hash, &clean_zero(entry.gain).to_bits().to_le_bytes());
    }
    hash = fnv_update(hash, &clean_zero(solution.energy).to_bits().to_le_bytes());
    hash = fnv_update(hash, &(solution.active_basis_count as u64).to_le_bytes());
    hash = fnv_update(
        hash,
        &clean_zero(solution.spread_angle_deg)
            .to_bits()
            .to_le_bytes(),
    );
    hash = fnv_update(hash, &[u8::from(solution.used_fallback)]);
    hash
}

fn validate_threshold(min_determinant: f64) -> Result<(), VbapError> {
    if !min_determinant.is_finite() || min_determinant <= 0.0 {
        return Err(VbapError::InvalidThreshold(min_determinant));
    }
    Ok(())
}

fn validate_speakers_2d(speakers: Vec<Speaker2d>) -> Result<Vec<Speaker2d>, VbapError> {
    if speakers.len() < 2 {
        return Err(VbapError::InsufficientSpeakers {
            required: 2,
            actual: speakers.len(),
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut normalized = Vec::with_capacity(speakers.len());
    for speaker in speakers {
        if !seen_ids.insert(speaker.id) {
            return Err(VbapError::DuplicateSpeakerId(speaker.id));
        }
        let dir = speaker.direction.normalize()?;
        for existing in &normalized {
            let existing: &Speaker2d = existing;
            if dir.dot(existing.direction) >= DUPLICATE_DIRECTION_COS {
                return Err(VbapError::DuplicateSpeakerDirection {
                    first: existing.id,
                    second: speaker.id,
                });
            }
        }
        normalized.push(Speaker2d {
            id: speaker.id,
            direction: dir,
        });
    }
    Ok(normalized)
}

fn validate_speakers_3d(speakers: Vec<Speaker3d>) -> Result<Vec<Speaker3d>, VbapError> {
    if speakers.len() < 3 {
        return Err(VbapError::InsufficientSpeakers {
            required: 3,
            actual: speakers.len(),
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut normalized = Vec::with_capacity(speakers.len());
    for speaker in speakers {
        if !seen_ids.insert(speaker.id) {
            return Err(VbapError::DuplicateSpeakerId(speaker.id));
        }
        let dir = speaker.direction.normalize()?;
        for existing in &normalized {
            let existing: &Speaker3d = existing;
            if dir.dot(existing.direction) >= DUPLICATE_DIRECTION_COS {
                return Err(VbapError::DuplicateSpeakerDirection {
                    first: existing.id,
                    second: speaker.id,
                });
            }
        }
        normalized.push(Speaker3d {
            id: speaker.id,
            direction: dir,
        });
    }
    Ok(normalized)
}

fn finalize_solution(
    speakers: &[Speaker2d],
    accum: &mut [f64],
    active_basis_count: usize,
    spread_angle_deg: f64,
    used_fallback: bool,
) -> Result<PanSolution, VbapError> {
    let energy_norm = normalize_gains_l2(accum)?;
    let mut entries = Vec::new();
    for (idx, gain) in accum.iter().enumerate() {
        if *gain > 0.0 {
            entries.push(GainEntry {
                speaker_id: speakers[idx].id,
                gain: clean_zero(*gain),
            });
        }
    }
    entries.sort_by_key(|entry| entry.speaker_id);
    let energy = compute_energy(&entries);
    if !energy_norm.is_finite() || energy <= 0.0 {
        return Err(VbapError::EnergyNormalizationFailed(energy));
    }
    Ok(PanSolution {
        gains: entries,
        energy,
        active_basis_count,
        spread_angle_deg,
        used_fallback,
    })
}

fn clean_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
