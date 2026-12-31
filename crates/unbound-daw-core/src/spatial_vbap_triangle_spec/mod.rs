use std::collections::BTreeSet;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_SPEAKERS: usize = 3;
const MAX_SPEAKERS: usize = 32;
const MIN_VECTOR_NORM: f64 = 1.0e-9;
const MIN_DET: f64 = 1.0e-6;
const PLANE_TOL: f64 = 1.0e-7;
const GAIN_TOL: f64 = 1.0e-7;
const MAX_SPREAD_DEG: f64 = 90.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VbapSpecError {
    InsufficientSpeakers { count: usize },
    TooManySpeakers { count: usize, max: usize },
    DuplicateSpeakerId { id: u16 },
    NonFiniteInput { field: &'static str },
    ZeroLengthVector { label: &'static str },
    CoplanarSpeakers,
    DegenerateTriangle { indices: [usize; 3] },
    InvalidTriangleIndex { index: usize, count: usize },
    InvalidActiveSet,
    InvalidSpreadAngle { angle_deg: String },
    InvalidSampleGrid,
}

impl VbapSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InsufficientSpeakers { .. } => "三维扬声器三角剖分至少需要 3 个扬声器",
            Self::TooManySpeakers { .. } => "扬声器数量超出规范上限",
            Self::DuplicateSpeakerId { .. } => "扬声器标识存在重复",
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::ZeroLengthVector { .. } => "方向向量长度过小无法归一化",
            Self::CoplanarSpeakers => "扬声器集合共面，无法构建有效的三维三角剖分",
            Self::DegenerateTriangle { .. } => "扬声器三角形退化，基矩阵不可逆",
            Self::InvalidTriangleIndex { .. } => "扬声器三角形索引越界",
            Self::InvalidActiveSet => "未找到覆盖目标方向的有效扬声器三角形",
            Self::InvalidSpreadAngle { .. } => "声源扩散角度超出允许范围（0 至 90 度）",
            Self::InvalidSampleGrid => "覆盖率采样网格步数必须大于 0",
        }
    }
}

impl fmt::Display for VbapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientSpeakers { count } => {
                write!(
                    f,
                    "三维扬声器三角剖分至少需要 3 个扬声器，当前为 {count} 个"
                )
            }
            Self::TooManySpeakers { count, max } => {
                write!(f, "扬声器数量 {count} 超出规范上限 {max}")
            }
            Self::DuplicateSpeakerId { id } => {
                write!(f, "扬声器标识 {id} 重复")
            }
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段 {field} 包含非法数值（NaN 或无穷大）")
            }
            Self::ZeroLengthVector { label } => {
                write!(f, "方向向量 {label} 长度过小无法归一化")
            }
            Self::CoplanarSpeakers => {
                write!(f, "扬声器集合共面，无法构建有效的三维三角剖分")
            }
            Self::DegenerateTriangle { indices } => {
                write!(
                    f,
                    "扬声器三角形 [{}, {}, {}] 退化，基矩阵不可逆",
                    indices[0], indices[1], indices[2]
                )
            }
            Self::InvalidTriangleIndex { index, count } => {
                write!(f, "扬声器三角形索引 {index} 越界，扬声器总数为 {count}")
            }
            Self::InvalidActiveSet => {
                write!(f, "未找到覆盖目标方向的有效扬声器三角形")
            }
            Self::InvalidSpreadAngle { angle_deg } => {
                write!(f, "声源扩散角度 {angle_deg} 度超出允许范围（0 至 90 度）")
            }
            Self::InvalidSampleGrid => {
                write!(f, "覆盖率采样网格步数必须大于 0")
            }
        }
    }
}

impl Error for VbapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x: sanitize_zero(x),
            y: sanitize_zero(y),
            z: sanitize_zero(z),
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn from_spherical_deg(azimuth_deg: f64, elevation_deg: f64) -> Result<Self, VbapSpecError> {
        if !azimuth_deg.is_finite() {
            return Err(VbapSpecError::NonFiniteInput {
                field: "azimuth_deg",
            });
        }
        if !elevation_deg.is_finite() {
            return Err(VbapSpecError::NonFiniteInput {
                field: "elevation_deg",
            });
        }
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        Ok(Self::new(cos_el * az.sin(), cos_el * az.cos(), el.sin()))
    }

    pub fn to_spherical_deg(self) -> Result<(f64, f64), VbapSpecError> {
        let unit = self.normalized("direction")?;
        let az = unit.x.atan2(unit.y).to_degrees();
        let el = unit.z.clamp(-1.0, 1.0).asin().to_degrees();
        Ok((sanitize_zero(az), sanitize_zero(el)))
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn norm(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn normalized(self, label: &'static str) -> Result<Self, VbapSpecError> {
        if !self.is_finite() {
            return Err(VbapSpecError::NonFiniteInput { field: label });
        }
        let len = self.norm();
        if !len.is_finite() || len < MIN_VECTOR_NORM {
            return Err(VbapSpecError::ZeroLengthVector { label });
        }
        Ok(Self::new(self.x / len, self.y / len, self.z / len))
    }

    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn scale(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerNode {
    pub id: u16,
    pub direction: Vec3,
}

impl SpeakerNode {
    pub fn new(id: u16, direction: Vec3) -> Self {
        Self { id, direction }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GainNormalization {
    None,
    ConstantAmplitude,
    ConstantPower,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerTriplet {
    pub indices: [usize; 3],
    pub speaker_ids: [u16; 3],
    pub determinant: f64,
    pub inv_basis: [[f64; 3]; 3],
    pub min_edge_angle_deg: f64,
    pub solid_angle_sr: f64,
}

impl SpeakerTriplet {
    pub fn solve_raw_gains(&self, direction: Vec3) -> [f64; 3] {
        [
            sanitize_zero(
                self.inv_basis[0][0] * direction.x
                    + self.inv_basis[0][1] * direction.y
                    + self.inv_basis[0][2] * direction.z,
            ),
            sanitize_zero(
                self.inv_basis[1][0] * direction.x
                    + self.inv_basis[1][1] * direction.y
                    + self.inv_basis[1][2] * direction.z,
            ),
            sanitize_zero(
                self.inv_basis[2][0] * direction.x
                    + self.inv_basis[2][1] * direction.y
                    + self.inv_basis[2][2] * direction.z,
            ),
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapPanResult {
    pub active_triplet: Option<usize>,
    pub gains: Vec<f64>,
    pub normalization: GainNormalization,
    pub exact_coverage: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoverageReport {
    pub total_samples: usize,
    pub covered_samples: usize,
    pub uncovered_samples: usize,
    pub min_determinant: f64,
    pub max_determinant: f64,
    pub total_solid_angle_sr: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapTriangulationSpec {
    speakers: Vec<SpeakerNode>,
    triplets: Vec<SpeakerTriplet>,
}

impl VbapTriangulationSpec {
    pub fn min_speakers() -> usize {
        MIN_SPEAKERS
    }

    pub fn max_speakers() -> usize {
        MAX_SPEAKERS
    }

    pub fn speakers(&self) -> &[SpeakerNode] {
        &self.speakers
    }

    pub fn triplets(&self) -> &[SpeakerTriplet] {
        &self.triplets
    }

    pub fn build(speakers: &[SpeakerNode]) -> Result<Self, VbapSpecError> {
        let normalized_speakers = validate_and_normalize_speakers(speakers)?;
        let n = normalized_speakers.len();
        let mut raw_triplets: Vec<[usize; 3]> = Vec::new();
        let mut seen: BTreeSet<[usize; 3]> = BTreeSet::new();

        for i in 0..n {
            for j in (i + 1)..n {
                for k in (j + 1)..n {
                    let a = normalized_speakers[i].direction;
                    let b = normalized_speakers[j].direction;
                    let c = normalized_speakers[k].direction;
                    let e1 = b.sub(a);
                    let e2 = c.sub(a);
                    let normal = e1.cross(e2);
                    let normal_len = normal.norm();
                    if normal_len < MIN_DET {
                        continue;
                    }
                    let unit_n = normal.scale(1.0 / normal_len);
                    let offset = unit_n.dot(a);
                    let mut pos = false;
                    let mut neg = false;
                    for (m, spk) in normalized_speakers.iter().enumerate() {
                        if m == i || m == j || m == k {
                            continue;
                        }
                        let dist = unit_n.dot(spk.direction) - offset;
                        if dist > PLANE_TOL {
                            pos = true;
                        } else if dist < -PLANE_TOL {
                            neg = true;
                        }
                        if pos && neg {
                            break;
                        }
                    }
                    if pos && neg {
                        continue;
                    }
                    let mut ordered = if pos { [i, k, j] } else { [i, j, k] };
                    let det = det3(
                        normalized_speakers[ordered[0]].direction,
                        normalized_speakers[ordered[1]].direction,
                        normalized_speakers[ordered[2]].direction,
                    );
                    if det.abs() < MIN_DET {
                        continue;
                    }
                    if det < 0.0 {
                        ordered.swap(1, 2);
                    }
                    let key = canonical_triplet_key(ordered);
                    if seen.insert(key) {
                        raw_triplets.push(ordered);
                    }
                }
            }
        }

        if raw_triplets.is_empty() {
            return Err(VbapSpecError::CoplanarSpeakers);
        }

        let mut triplets = Vec::with_capacity(raw_triplets.len());
        for indices in raw_triplets {
            let triplet = build_triplet(&normalized_speakers, indices)?;
            triplets.push(triplet);
        }
        triplets.sort_by_key(|t| t.indices);

        Ok(Self {
            speakers: normalized_speakers,
            triplets,
        })
    }

    pub fn from_triplets(
        speakers: &[SpeakerNode],
        triplet_indices: &[[usize; 3]],
    ) -> Result<Self, VbapSpecError> {
        let normalized_speakers = validate_and_normalize_speakers(speakers)?;
        let count = normalized_speakers.len();
        if triplet_indices.is_empty() {
            return Err(VbapSpecError::CoplanarSpeakers);
        }

        let mut seen: BTreeSet<[usize; 3]> = BTreeSet::new();
        let mut triplets = Vec::with_capacity(triplet_indices.len());
        for &raw in triplet_indices {
            for idx in raw {
                if idx >= count {
                    return Err(VbapSpecError::InvalidTriangleIndex { index: idx, count });
                }
            }
            let key = canonical_triplet_key(raw);
            if !seen.insert(key) {
                continue;
            }
            let mut ordered = raw;
            let det = det3(
                normalized_speakers[ordered[0]].direction,
                normalized_speakers[ordered[1]].direction,
                normalized_speakers[ordered[2]].direction,
            );
            if det.abs() < MIN_DET {
                return Err(VbapSpecError::DegenerateTriangle { indices: raw });
            }
            if det < 0.0 {
                ordered.swap(1, 2);
            }
            let triplet = build_triplet(&normalized_speakers, ordered)?;
            triplets.push(triplet);
        }
        triplets.sort_by_key(|t| t.indices);

        Ok(Self {
            speakers: normalized_speakers,
            triplets,
        })
    }

    pub fn pan_strict(
        &self,
        direction: Vec3,
        normalization: GainNormalization,
    ) -> Result<VbapPanResult, VbapSpecError> {
        let result = self.pan(direction, normalization)?;
        if !result.exact_coverage {
            return Err(VbapSpecError::InvalidActiveSet);
        }
        Ok(result)
    }

    pub fn pan(
        &self,
        direction: Vec3,
        normalization: GainNormalization,
    ) -> Result<VbapPanResult, VbapSpecError> {
        let unit = direction.normalized("target_direction")?;
        let mut best_exact: Option<(usize, f64, [f64; 3])> = None;
        let mut best_fallback: Option<(usize, f64, [f64; 3])> = None;

        for (t_idx, triplet) in self.triplets.iter().enumerate() {
            let raw = triplet.solve_raw_gains(unit);
            if !raw[0].is_finite() || !raw[1].is_finite() || !raw[2].is_finite() {
                continue;
            }
            let min_g = raw[0].min(raw[1]).min(raw[2]);
            let clipped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
            let sum_clipped = clipped[0] + clipped[1] + clipped[2];
            if min_g >= -GAIN_TOL && sum_clipped > MIN_VECTOR_NORM {
                match best_exact {
                    None => best_exact = Some((t_idx, min_g, clipped)),
                    Some((_, prev_min, _)) if min_g > prev_min + 1.0e-12 => {
                        best_exact = Some((t_idx, min_g, clipped));
                    }
                    _ => {}
                }
            } else if sum_clipped > MIN_VECTOR_NORM {
                match best_fallback {
                    None => best_fallback = Some((t_idx, min_g, clipped)),
                    Some((_, prev_min, _)) if min_g > prev_min + 1.0e-12 => {
                        best_fallback = Some((t_idx, min_g, clipped));
                    }
                    _ => {}
                }
            }
        }

        let (selected, exact_coverage) = if let Some(exact) = best_exact {
            (exact, true)
        } else if let Some(fallback) = best_fallback {
            (fallback, false)
        } else {
            return Err(VbapSpecError::InvalidActiveSet);
        };

        let mut gains = vec![0.0; self.speakers.len()];
        let triplet = &self.triplets[selected.0];
        let normed = normalize_gains(&selected.2, normalization);
        gains[triplet.indices[0]] = sanitize_zero(normed[0]);
        gains[triplet.indices[1]] = sanitize_zero(normed[1]);
        gains[triplet.indices[2]] = sanitize_zero(normed[2]);

        Ok(VbapPanResult {
            active_triplet: Some(selected.0),
            gains,
            normalization,
            exact_coverage,
        })
    }

    pub fn pan_with_spread(
        &self,
        direction: Vec3,
        spread_deg: f64,
        normalization: GainNormalization,
    ) -> Result<VbapPanResult, VbapSpecError> {
        if !spread_deg.is_finite() {
            return Err(VbapSpecError::NonFiniteInput {
                field: "spread_deg",
            });
        }
        if !(0.0..=MAX_SPREAD_DEG).contains(&spread_deg) {
            return Err(VbapSpecError::InvalidSpreadAngle {
                angle_deg: format!("{spread_deg:.3}"),
            });
        }
        let unit = direction.normalized("target_direction")?;
        if spread_deg <= 1.0e-6 {
            return self.pan(unit, normalization);
        }

        let ref_axis = if unit.z.abs() < 0.9 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(1.0, 0.0, 0.0)
        };
        let u = ref_axis.cross(unit).normalized("spread_basis_u")?;
        let v = unit.cross(u).normalized("spread_basis_v")?;
        let angle = spread_deg.to_radians();
        let cos_a = angle.cos();
        let sin_a = angle.sin();
        let sample_dirs = [
            unit,
            unit.scale(cos_a).add(u.scale(sin_a)),
            unit.scale(cos_a).add(u.scale(-sin_a)),
            unit.scale(cos_a).add(v.scale(sin_a)),
            unit.scale(cos_a).add(v.scale(-sin_a)),
        ];

        let mut accum = vec![0.0_f64; self.speakers.len()];
        let mut all_exact = true;
        let center_result = self.pan(unit, GainNormalization::ConstantPower)?;
        if !center_result.exact_coverage {
            all_exact = false;
        }
        for (i, g) in center_result.gains.iter().enumerate() {
            accum[i] += match normalization {
                GainNormalization::ConstantPower => g * g,
                _ => *g,
            };
        }
        for dir in sample_dirs.iter().skip(1) {
            let res = self.pan(*dir, GainNormalization::ConstantPower)?;
            if !res.exact_coverage {
                all_exact = false;
            }
            for (i, g) in res.gains.iter().enumerate() {
                accum[i] += match normalization {
                    GainNormalization::ConstantPower => g * g,
                    _ => *g,
                };
            }
        }
        if matches!(normalization, GainNormalization::ConstantPower) {
            for val in &mut accum {
                *val = val.max(0.0).sqrt();
            }
        } else {
            let scale = 1.0 / sample_dirs.len() as f64;
            for val in &mut accum {
                *val *= scale;
            }
        }

        let normalized = normalize_slice(&accum, normalization);
        Ok(VbapPanResult {
            active_triplet: center_result.active_triplet,
            gains: normalized,
            normalization,
            exact_coverage: all_exact,
        })
    }

    pub fn validate_layout_coverage(
        &self,
        azimuth_steps: usize,
        elevation_steps: usize,
    ) -> Result<CoverageReport, VbapSpecError> {
        if azimuth_steps == 0 || elevation_steps == 0 {
            return Err(VbapSpecError::InvalidSampleGrid);
        }
        let mut total_samples = 0_usize;
        let mut covered_samples = 0_usize;
        for e in 0..elevation_steps {
            let el = if elevation_steps == 1 {
                0.0
            } else {
                -90.0 + 180.0 * (e as f64) / ((elevation_steps - 1) as f64)
            };
            for a in 0..azimuth_steps {
                let az = -180.0 + 360.0 * (a as f64) / (azimuth_steps as f64);
                let dir = Vec3::from_spherical_deg(az, el)?;
                total_samples += 1;
                if let Ok(res) = self.pan(dir, GainNormalization::ConstantPower)
                    && res.exact_coverage
                {
                    covered_samples += 1;
                }
            }
        }

        let mut min_det = f64::INFINITY;
        let mut max_det = 0.0_f64;
        let mut total_solid_angle_sr = 0.0_f64;
        for triplet in &self.triplets {
            let abs_det = triplet.determinant.abs();
            if abs_det < min_det {
                min_det = abs_det;
            }
            if abs_det > max_det {
                max_det = abs_det;
            }
            total_solid_angle_sr += triplet.solid_angle_sr;
        }
        if !min_det.is_finite() {
            min_det = 0.0;
        }

        Ok(CoverageReport {
            total_samples,
            covered_samples,
            uncovered_samples: total_samples.saturating_sub(covered_samples),
            min_determinant: sanitize_zero(min_det),
            max_determinant: sanitize_zero(max_det),
            total_solid_angle_sr: sanitize_zero(total_solid_angle_sr),
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_update_u64(hash, self.speakers.len() as u64);
        for spk in &self.speakers {
            hash = fnv1a_update_u64(hash, spk.id as u64);
            hash = fnv1a_update_u64(hash, spk.direction.x.to_bits());
            hash = fnv1a_update_u64(hash, spk.direction.y.to_bits());
            hash = fnv1a_update_u64(hash, spk.direction.z.to_bits());
        }
        hash = fnv1a_update_u64(hash, self.triplets.len() as u64);
        for triplet in &self.triplets {
            for idx in triplet.indices {
                hash = fnv1a_update_u64(hash, idx as u64);
            }
        }
        hash
    }
}

fn validate_and_normalize_speakers(
    speakers: &[SpeakerNode],
) -> Result<Vec<SpeakerNode>, VbapSpecError> {
    let count = speakers.len();
    if count < MIN_SPEAKERS {
        return Err(VbapSpecError::InsufficientSpeakers { count });
    }
    if count > MAX_SPEAKERS {
        return Err(VbapSpecError::TooManySpeakers {
            count,
            max: MAX_SPEAKERS,
        });
    }

    let mut seen_ids: BTreeSet<u16> = BTreeSet::new();
    let mut normalized = Vec::with_capacity(count);
    for spk in speakers {
        if !seen_ids.insert(spk.id) {
            return Err(VbapSpecError::DuplicateSpeakerId { id: spk.id });
        }
        let unit = spk.direction.normalized("speaker_direction")?;
        normalized.push(SpeakerNode {
            id: spk.id,
            direction: unit,
        });
    }
    Ok(normalized)
}

fn build_triplet(
    speakers: &[SpeakerNode],
    indices: [usize; 3],
) -> Result<SpeakerTriplet, VbapSpecError> {
    let a = speakers[indices[0]].direction;
    let b = speakers[indices[1]].direction;
    let c = speakers[indices[2]].direction;
    let det = det3(a, b, c);
    if !det.is_finite() || det.abs() < MIN_DET {
        return Err(VbapSpecError::DegenerateTriangle { indices });
    }
    let inv_basis = invert_basis_columns(a, b, c, det);
    let ang_ab = angle_deg(a, b);
    let ang_bc = angle_deg(b, c);
    let ang_ca = angle_deg(c, a);
    let min_edge_angle_deg = ang_ab.min(ang_bc).min(ang_ca);
    let solid_angle_sr = spherical_solid_angle(a, b, c, det);

    Ok(SpeakerTriplet {
        indices,
        speaker_ids: [
            speakers[indices[0]].id,
            speakers[indices[1]].id,
            speakers[indices[2]].id,
        ],
        determinant: sanitize_zero(det),
        inv_basis,
        min_edge_angle_deg: sanitize_zero(min_edge_angle_deg),
        solid_angle_sr: sanitize_zero(solid_angle_sr),
    })
}

fn canonical_triplet_key(indices: [usize; 3]) -> [usize; 3] {
    let mut key = indices;
    key.sort_unstable();
    key
}

fn det3(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    a.dot(b.cross(c))
}

fn invert_basis_columns(a: Vec3, b: Vec3, c: Vec3, det: f64) -> [[f64; 3]; 3] {
    let inv_det = 1.0 / det;
    let r0 = b.cross(c).scale(inv_det);
    let r1 = c.cross(a).scale(inv_det);
    let r2 = a.cross(b).scale(inv_det);
    [[r0.x, r0.y, r0.z], [r1.x, r1.y, r1.z], [r2.x, r2.y, r2.z]]
}

fn angle_deg(a: Vec3, b: Vec3) -> f64 {
    a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
}

fn spherical_solid_angle(a: Vec3, b: Vec3, c: Vec3, det: f64) -> f64 {
    let denom = 1.0 + a.dot(b) + b.dot(c) + c.dot(a);
    let omega = 2.0 * det.abs().atan2(denom);
    if omega < 0.0 { omega + 2.0 * PI } else { omega }
}

fn normalize_gains(raw: &[f64; 3], mode: GainNormalization) -> [f64; 3] {
    match mode {
        GainNormalization::None => *raw,
        GainNormalization::ConstantAmplitude => {
            let sum = raw[0] + raw[1] + raw[2];
            if sum > MIN_VECTOR_NORM {
                [raw[0] / sum, raw[1] / sum, raw[2] / sum]
            } else {
                [0.0, 0.0, 0.0]
            }
        }
        GainNormalization::ConstantPower => {
            let norm = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
            if norm > MIN_VECTOR_NORM {
                [raw[0] / norm, raw[1] / norm, raw[2] / norm]
            } else {
                [0.0, 0.0, 0.0]
            }
        }
    }
}

fn normalize_slice(raw: &[f64], mode: GainNormalization) -> Vec<f64> {
    match mode {
        GainNormalization::None => raw.iter().map(|v| sanitize_zero(*v)).collect(),
        GainNormalization::ConstantAmplitude => {
            let sum: f64 = raw.iter().sum();
            if sum > MIN_VECTOR_NORM {
                raw.iter().map(|v| sanitize_zero(*v / sum)).collect()
            } else {
                vec![0.0; raw.len()]
            }
        }
        GainNormalization::ConstantPower => {
            let norm = raw.iter().map(|v| v * v).sum::<f64>().sqrt();
            if norm > MIN_VECTOR_NORM {
                raw.iter().map(|v| sanitize_zero(*v / norm)).collect()
            } else {
                vec![0.0; raw.len()]
            }
        }
    }
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
