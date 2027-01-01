use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

fn default_vector_epsilon() -> f64 {
    1e-9
}

fn default_det_epsilon() -> f64 {
    1e-6
}

fn default_gain_epsilon() -> f64 {
    -1e-7
}

#[derive(Debug, Clone, PartialEq)]
pub enum Vbap3dError {
    ZeroLengthVector { context: &'static str },
    DuplicateSpeakerInTriplet { speaker_id: u32 },
    SpeakerNotFound { speaker_id: u32 },
    DegenerateTriplet { det: f64, threshold: f64 },
    InvalidTolerance { value: f64 },
    InvalidAngle { context: &'static str, value: f64 },
    EmptySpeakerSet,
    EmptyTripletSet,
    DuplicateSpeakerId { speaker_id: u32 },
    NoCoveringTriplet,
}

impl fmt::Display for Vbap3dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroLengthVector { context } => {
                write!(f, "{context}方向向量长度为零或包含非有限数值")
            }
            Self::DuplicateSpeakerInTriplet { speaker_id } => {
                write!(f, "扬声器三元组包含重复编号：{speaker_id}")
            }
            Self::SpeakerNotFound { speaker_id } => {
                write!(f, "未在拓扑中找到编号为 {speaker_id} 的扬声器")
            }
            Self::DegenerateTriplet { det, threshold } => {
                write!(
                    f,
                    "扬声器三元组矩阵行列式奇异或退化（det={det:.8}，阈值={threshold:.8}）"
                )
            }
            Self::InvalidTolerance { value } => {
                write!(f, "容差参数无效（{value}），必须为有限数值且满足范围要求")
            }
            Self::InvalidAngle { context, value } => {
                write!(f, "{context}角度无效（{value}），必须为有限数值")
            }
            Self::EmptySpeakerSet => {
                write!(f, "扬声器列表为空，无法构建三维 VBAP 拓扑")
            }
            Self::EmptyTripletSet => {
                write!(f, "扬声器三元组列表为空，无法执行三维声像投影")
            }
            Self::DuplicateSpeakerId { speaker_id } => {
                write!(f, "拓扑中存在重复的扬声器编号：{speaker_id}")
            }
            Self::NoCoveringTriplet => {
                write!(f, "未找到覆盖目标声源方向的有效扬声器三元组")
            }
        }
    }
}

impl Error for Vbap3dError {}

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

    pub fn dot(self, rhs: Self) -> f64 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    pub fn norm_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn norm(self) -> f64 {
        self.norm_sq().sqrt()
    }

    pub fn normalize(self, epsilon: f64, context: &'static str) -> Result<Self, Vbap3dError> {
        if !epsilon.is_finite() || epsilon <= 0.0 {
            return Err(Vbap3dError::InvalidTolerance { value: epsilon });
        }
        if !self.is_finite() {
            return Err(Vbap3dError::ZeroLengthVector { context });
        }
        let len = self.norm();
        if !len.is_finite() || len <= epsilon {
            return Err(Vbap3dError::ZeroLengthVector { context });
        }
        Ok(Self {
            x: self.x / len,
            y: self.y / len,
            z: self.z / len,
        })
    }

    pub fn from_azimuth_elevation_deg(
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, Vbap3dError> {
        if !azimuth_deg.is_finite() {
            return Err(Vbap3dError::InvalidAngle {
                context: "方位角",
                value: azimuth_deg,
            });
        }
        if !elevation_deg.is_finite() {
            return Err(Vbap3dError::InvalidAngle {
                context: "仰角",
                value: elevation_deg,
            });
        }
        let az = azimuth_deg.to_radians();
        let el = elevation_deg.to_radians();
        let cos_el = el.cos();
        Ok(Self {
            x: cos_el * az.cos(),
            y: cos_el * az.sin(),
            z: el.sin(),
        })
    }

    pub fn angle_rad(self, rhs: Self) -> f64 {
        let dot = self.dot(rhs).clamp(-1.0, 1.0);
        dot.acos()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub rows: [[f64; 3]; 3],
}

impl Mat3 {
    pub fn from_columns(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self {
            rows: [[c0.x, c1.x, c2.x], [c0.y, c1.y, c2.y], [c0.z, c1.z, c2.z]],
        }
    }

    pub fn determinant(self) -> f64 {
        let r = self.rows;
        r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1])
            - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0])
            + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0])
    }

    pub fn try_inverse(self, det_epsilon: f64) -> Result<Self, Vbap3dError> {
        if !det_epsilon.is_finite() || det_epsilon <= 0.0 {
            return Err(Vbap3dError::InvalidTolerance { value: det_epsilon });
        }
        let det = self.determinant();
        if !det.is_finite() || det.abs() <= det_epsilon {
            return Err(Vbap3dError::DegenerateTriplet {
                det,
                threshold: det_epsilon,
            });
        }
        let r = self.rows;
        let inv_det = 1.0 / det;
        let inv = Self {
            rows: [
                [
                    (r[1][1] * r[2][2] - r[1][2] * r[2][1]) * inv_det,
                    (r[0][2] * r[2][1] - r[0][1] * r[2][2]) * inv_det,
                    (r[0][1] * r[1][2] - r[0][2] * r[1][1]) * inv_det,
                ],
                [
                    (r[1][2] * r[2][0] - r[1][0] * r[2][2]) * inv_det,
                    (r[0][0] * r[2][2] - r[0][2] * r[2][0]) * inv_det,
                    (r[0][2] * r[1][0] - r[0][0] * r[1][2]) * inv_det,
                ],
                [
                    (r[1][0] * r[2][1] - r[1][1] * r[2][0]) * inv_det,
                    (r[0][1] * r[2][0] - r[0][0] * r[2][1]) * inv_det,
                    (r[0][0] * r[1][1] - r[0][1] * r[1][0]) * inv_det,
                ],
            ],
        };
        Ok(inv)
    }

    pub fn mul_vec(self, v: Vec3) -> [f64; 3] {
        let r = self.rows;
        [
            r[0][0] * v.x + r[0][1] * v.y + r[0][2] * v.z,
            r[1][0] * v.x + r[1][1] * v.y + r[1][2] * v.z,
            r[2][0] * v.x + r[2][1] * v.y + r[2][2] * v.z,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapSpeaker {
    pub id: u32,
    pub label: String,
    pub direction: Vec3,
}

impl VbapSpeaker {
    pub fn new(
        id: u32,
        label: String,
        position: Vec3,
        vector_epsilon: f64,
    ) -> Result<Self, Vbap3dError> {
        let direction = position.normalize(vector_epsilon, "扬声器")?;
        Ok(Self {
            id,
            label,
            direction,
        })
    }

    pub fn from_angles_deg(
        id: u32,
        label: String,
        azimuth_deg: f64,
        elevation_deg: f64,
        vector_epsilon: f64,
    ) -> Result<Self, Vbap3dError> {
        let pos = Vec3::from_azimuth_elevation_deg(azimuth_deg, elevation_deg)?;
        Self::new(id, label, pos, vector_epsilon)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VbapFallbackPolicy {
    Error,
    NearestSpeaker,
    NearestPair,
    ClampedBestTriplet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapTriplet {
    pub speaker_ids: [u32; 3],
    pub directions: [Vec3; 3],
    pub basis_inverse: Mat3,
    pub determinant: f64,
}

impl VbapTriplet {
    pub fn build(
        speakers: &[VbapSpeaker],
        speaker_ids: [u32; 3],
        det_epsilon: f64,
    ) -> Result<Self, Vbap3dError> {
        if speaker_ids[0] == speaker_ids[1] || speaker_ids[0] == speaker_ids[2] {
            return Err(Vbap3dError::DuplicateSpeakerInTriplet {
                speaker_id: speaker_ids[0],
            });
        }
        if speaker_ids[1] == speaker_ids[2] {
            return Err(Vbap3dError::DuplicateSpeakerInTriplet {
                speaker_id: speaker_ids[1],
            });
        }

        let mut directions = [Vec3::new(0.0, 0.0, 0.0); 3];
        for (slot, &sid) in directions.iter_mut().zip(speaker_ids.iter()) {
            let found = speakers.iter().find(|s| s.id == sid);
            match found {
                Some(speaker) => *slot = speaker.direction,
                None => return Err(Vbap3dError::SpeakerNotFound { speaker_id: sid }),
            }
        }

        let basis = Mat3::from_columns(directions[0], directions[1], directions[2]);
        let determinant = basis.determinant();
        let basis_inverse = basis.try_inverse(det_epsilon)?;

        Ok(Self {
            speaker_ids,
            directions,
            basis_inverse,
            determinant,
        })
    }

    pub fn project_unnormalized(&self, unit_source: Vec3) -> [f64; 3] {
        self.basis_inverse.mul_vec(unit_source)
    }

    pub fn min_raw_gain(&self, unit_source: Vec3) -> f64 {
        let g = self.project_unnormalized(unit_source);
        g[0].min(g[1]).min(g[2])
    }

    pub fn contains_direction(&self, unit_source: Vec3, gain_epsilon: f64) -> bool {
        self.min_raw_gain(unit_source) >= gain_epsilon
    }

    pub fn coverage_solid_angle_sr(&self) -> f64 {
        let a = self.directions[0];
        let b = self.directions[1];
        let c = self.directions[2];
        let numerator = a.dot(b.cross(c)).abs();
        let denominator = 1.0 + a.dot(b) + b.dot(c) + c.dot(a);
        let half_omega = numerator.atan2(denominator);
        let omega = 2.0 * half_omega;
        if omega < 0.0 { omega + 2.0 * PI } else { omega }
    }

    pub fn max_pair_angle_deg(&self) -> f64 {
        let a01 = self.directions[0].angle_rad(self.directions[1]);
        let a12 = self.directions[1].angle_rad(self.directions[2]);
        let a20 = self.directions[2].angle_rad(self.directions[0]);
        a01.max(a12).max(a20).to_degrees()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapGainSolution {
    pub speaker_ids: Vec<u32>,
    pub gains: Vec<f64>,
    pub triplet_index: Option<usize>,
    pub used_fallback: bool,
    pub raw_power_norm: f64,
}

impl VbapGainSolution {
    pub fn normalized_energy(&self) -> f64 {
        self.gains.iter().map(|g| g * g).sum()
    }

    pub fn gain_for(&self, speaker_id: u32) -> f64 {
        for (&id, &gain) in self.speaker_ids.iter().zip(self.gains.iter()) {
            if id == speaker_id {
                return gain;
            }
        }
        0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap3dTopology {
    pub speakers: Vec<VbapSpeaker>,
    pub triplets: Vec<VbapTriplet>,
    pub vector_epsilon: f64,
    pub det_epsilon: f64,
    pub gain_epsilon: f64,
}

impl Vbap3dTopology {
    pub fn with_defaults(
        speakers: Vec<VbapSpeaker>,
        triplet_ids: &[[u32; 3]],
    ) -> Result<Self, Vbap3dError> {
        Self::new(
            speakers,
            triplet_ids,
            default_vector_epsilon(),
            default_det_epsilon(),
            default_gain_epsilon(),
        )
    }

    pub fn new(
        speakers: Vec<VbapSpeaker>,
        triplet_ids: &[[u32; 3]],
        vector_epsilon: f64,
        det_epsilon: f64,
        gain_epsilon: f64,
    ) -> Result<Self, Vbap3dError> {
        if !vector_epsilon.is_finite() || vector_epsilon <= 0.0 {
            return Err(Vbap3dError::InvalidTolerance {
                value: vector_epsilon,
            });
        }
        if !det_epsilon.is_finite() || det_epsilon <= 0.0 {
            return Err(Vbap3dError::InvalidTolerance { value: det_epsilon });
        }
        if !gain_epsilon.is_finite() || gain_epsilon > 0.0 {
            return Err(Vbap3dError::InvalidTolerance {
                value: gain_epsilon,
            });
        }
        if speakers.is_empty() {
            return Err(Vbap3dError::EmptySpeakerSet);
        }
        if triplet_ids.is_empty() {
            return Err(Vbap3dError::EmptyTripletSet);
        }

        for i in 0..speakers.len() {
            for j in (i + 1)..speakers.len() {
                if speakers[i].id == speakers[j].id {
                    return Err(Vbap3dError::DuplicateSpeakerId {
                        speaker_id: speakers[i].id,
                    });
                }
            }
        }

        let mut triplets = Vec::with_capacity(triplet_ids.len());
        for &ids in triplet_ids {
            triplets.push(VbapTriplet::build(&speakers, ids, det_epsilon)?);
        }

        Ok(Self {
            speakers,
            triplets,
            vector_epsilon,
            det_epsilon,
            gain_epsilon,
        })
    }

    pub fn solve(
        &self,
        source_direction: Vec3,
        policy: VbapFallbackPolicy,
    ) -> Result<VbapGainSolution, Vbap3dError> {
        let unit_source = source_direction.normalize(self.vector_epsilon, "声源")?;

        let mut best_covering: Option<(usize, [f64; 3], f64)> = None;
        for (idx, triplet) in self.triplets.iter().enumerate() {
            let raw = triplet.project_unnormalized(unit_source);
            let min_g = raw[0].min(raw[1]).min(raw[2]);
            if min_g >= self.gain_epsilon {
                let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
                let power_sq =
                    clamped[0] * clamped[0] + clamped[1] * clamped[1] + clamped[2] * clamped[2];
                if power_sq > self.vector_epsilon * self.vector_epsilon {
                    let should_replace = match best_covering {
                        None => true,
                        Some((_, _, prev_min)) => min_g > prev_min,
                    };
                    if should_replace {
                        best_covering = Some((idx, clamped, min_g));
                    }
                }
            }
        }

        if let Some((idx, clamped, _)) = best_covering {
            let triplet = &self.triplets[idx];
            let norm =
                (clamped[0] * clamped[0] + clamped[1] * clamped[1] + clamped[2] * clamped[2])
                    .sqrt();
            return Ok(VbapGainSolution {
                speaker_ids: triplet.speaker_ids.to_vec(),
                gains: vec![clamped[0] / norm, clamped[1] / norm, clamped[2] / norm],
                triplet_index: Some(idx),
                used_fallback: false,
                raw_power_norm: norm,
            });
        }

        self.apply_fallback(unit_source, policy)
    }

    pub fn solve_from_angles_deg(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
        policy: VbapFallbackPolicy,
    ) -> Result<VbapGainSolution, Vbap3dError> {
        let dir = Vec3::from_azimuth_elevation_deg(azimuth_deg, elevation_deg)?;
        self.solve(dir, policy)
    }

    pub fn total_coverage_solid_angle_sr(&self) -> f64 {
        self.triplets
            .iter()
            .map(VbapTriplet::coverage_solid_angle_sr)
            .sum()
    }

    pub fn coverage_fraction(&self) -> f64 {
        self.total_coverage_solid_angle_sr() / (4.0 * PI)
    }

    pub fn build_gain_matrix(
        &self,
        directions: &[Vec3],
        policy: VbapFallbackPolicy,
    ) -> Result<Vec<Vec<f64>>, Vbap3dError> {
        let mut matrix = Vec::with_capacity(directions.len());
        for &dir in directions {
            let solution = self.solve(dir, policy)?;
            let mut row = vec![0.0; self.speakers.len()];
            for (col, speaker) in self.speakers.iter().enumerate() {
                row[col] = solution.gain_for(speaker.id);
            }
            matrix.push(row);
        }
        Ok(matrix)
    }

    fn apply_fallback(
        &self,
        unit_source: Vec3,
        policy: VbapFallbackPolicy,
    ) -> Result<VbapGainSolution, Vbap3dError> {
        match policy {
            VbapFallbackPolicy::Error => Err(Vbap3dError::NoCoveringTriplet),
            VbapFallbackPolicy::NearestSpeaker => Ok(self.nearest_speaker_solution(unit_source)),
            VbapFallbackPolicy::NearestPair => Ok(self.nearest_pair_solution(unit_source)),
            VbapFallbackPolicy::ClampedBestTriplet => {
                let mut best: Option<(usize, [f64; 3], f64)> = None;
                for (idx, triplet) in self.triplets.iter().enumerate() {
                    let raw = triplet.project_unnormalized(unit_source);
                    let min_g = raw[0].min(raw[1]).min(raw[2]);
                    let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].max(0.0)];
                    let power_sq =
                        clamped[0] * clamped[0] + clamped[1] * clamped[1] + clamped[2] * clamped[2];
                    if power_sq <= self.vector_epsilon * self.vector_epsilon {
                        continue;
                    }
                    let should_replace = match best {
                        None => true,
                        Some((_, _, prev_min)) => min_g > prev_min,
                    };
                    if should_replace {
                        best = Some((idx, clamped, min_g));
                    }
                }
                match best {
                    Some((idx, clamped, _)) => {
                        let triplet = &self.triplets[idx];
                        let norm = (clamped[0] * clamped[0]
                            + clamped[1] * clamped[1]
                            + clamped[2] * clamped[2])
                            .sqrt();
                        Ok(VbapGainSolution {
                            speaker_ids: triplet.speaker_ids.to_vec(),
                            gains: vec![clamped[0] / norm, clamped[1] / norm, clamped[2] / norm],
                            triplet_index: Some(idx),
                            used_fallback: true,
                            raw_power_norm: norm,
                        })
                    }
                    None => Ok(self.nearest_speaker_solution(unit_source)),
                }
            }
        }
    }

    fn nearest_speaker_solution(&self, unit_source: Vec3) -> VbapGainSolution {
        let mut best_id = self.speakers[0].id;
        let mut best_dot = self.speakers[0].direction.dot(unit_source);
        for speaker in self.speakers.iter().skip(1) {
            let d = speaker.direction.dot(unit_source);
            if d > best_dot {
                best_dot = d;
                best_id = speaker.id;
            }
        }
        VbapGainSolution {
            speaker_ids: vec![best_id],
            gains: vec![1.0],
            triplet_index: None,
            used_fallback: true,
            raw_power_norm: 1.0,
        }
    }

    fn nearest_pair_solution(&self, unit_source: Vec3) -> VbapGainSolution {
        if self.speakers.len() == 1 {
            return self.nearest_speaker_solution(unit_source);
        }
        let mut ranked: Vec<(u32, f64)> = self
            .speakers
            .iter()
            .map(|s| (s.id, s.direction.dot(unit_source).max(0.0)))
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));

        let first = ranked[0];
        let second = ranked[1];
        if first.1 <= self.vector_epsilon && second.1 <= self.vector_epsilon {
            return self.nearest_speaker_solution(unit_source);
        }
        let norm = (first.1 * first.1 + second.1 * second.1).sqrt();
        VbapGainSolution {
            speaker_ids: vec![first.0, second.0],
            gains: vec![first.1 / norm, second.1 / norm],
            triplet_index: None,
            used_fallback: true,
            raw_power_norm: norm,
        }
    }
}

#[cfg(test)]
mod tests;
