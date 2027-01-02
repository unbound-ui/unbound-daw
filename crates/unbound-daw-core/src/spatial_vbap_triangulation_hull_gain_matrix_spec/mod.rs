use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VbapError {
    EmptyLayout,
    InsufficientSpeakers {
        count: usize,
        required: usize,
    },
    DuplicateSpeakerId {
        id: u32,
    },
    InvalidAngle {
        speaker_id: u32,
        field: &'static str,
        value_deg: String,
    },
    InvalidRadius {
        speaker_id: u32,
        value: String,
    },
    CoincidentSpeakers {
        first_id: u32,
        second_id: u32,
    },
    InvalidConfig {
        message: &'static str,
    },
    DegenerateHull {
        triangle_count: usize,
    },
    SingularMatrix {
        triangle_index: usize,
    },
    InvalidDirection {
        message: &'static str,
    },
    NoActiveTriangle,
    InvalidSpread {
        value: String,
    },
    ZeroEnergyOutput,
}

impl fmt::Display for VbapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLayout => write!(f, "扬声器布局不能为空"),
            Self::InsufficientSpeakers { count, required } => {
                write!(
                    f,
                    "实体扬声器数量不足：当前 {count}，至少需要 {required} 个以构成三维凸包"
                )
            }
            Self::DuplicateSpeakerId { id } => write!(f, "存在重复的扬声器编号：{id}"),
            Self::InvalidAngle {
                speaker_id,
                field,
                value_deg,
            } => write!(f, "扬声器 {speaker_id} 的{field}无效：{value_deg}"),
            Self::InvalidRadius { speaker_id, value } => {
                write!(f, "扬声器 {speaker_id} 的半径无效：{value}")
            }
            Self::CoincidentSpeakers {
                first_id,
                second_id,
            } => write!(f, "扬声器 {first_id} 与 {second_id} 方向重合或间距过小"),
            Self::InvalidConfig { message } => write!(f, "{message}"),
            Self::DegenerateHull { triangle_count } => {
                write!(
                    f,
                    "无法构建有效的三维凸包，有效三角形数量不足：{triangle_count}"
                )
            }
            Self::SingularMatrix { triangle_index } => {
                write!(
                    f,
                    "三角形 {triangle_index} 的 3x3 扬声器基矩阵奇异或共面退化"
                )
            }
            Self::InvalidDirection { message } => write!(f, "{message}"),
            Self::NoActiveTriangle => write!(f, "未找到覆盖目标声源方向的有效凸包三角形"),
            Self::InvalidSpread { value } => {
                write!(f, "声源扩散参数无效：{value}，需位于 [0.0, 1.0]")
            }
            Self::ZeroEnergyOutput => write!(f, "求解结果总能量为零，无法执行等功率归一化"),
        }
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

    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
            z: self.z + other.z,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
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
        if !self.x.is_finite() || !self.y.is_finite() || !self.z.is_finite() {
            return Err(VbapError::InvalidDirection {
                message: "方向向量包含非有限数值",
            });
        }
        let len = self.norm();
        if len <= 1e-12 {
            return Err(VbapError::InvalidDirection {
                message: "方向向量长度过小或为零向量",
            });
        }
        Ok(self.scale(1.0 / len))
    }

    pub fn angle_rad(self, other: Self) -> f64 {
        let denom = (self.norm_sq() * other.norm_sq()).sqrt();
        if denom <= 1e-15 {
            return 0.0;
        }
        let cos_val = (self.dot(other) / denom).clamp(-1.0, 1.0);
        cos_val.acos()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat3 {
    pub cols: [Vec3; 3],
}

impl Mat3 {
    pub fn from_cols(c0: Vec3, c1: Vec3, c2: Vec3) -> Self {
        Self { cols: [c0, c1, c2] }
    }

    pub fn det(&self) -> f64 {
        self.cols[0].dot(self.cols[1].cross(self.cols[2]))
    }

    pub fn inverse(&self, min_det_eps: f64, triangle_index: usize) -> Result<Self, VbapError> {
        let det = self.det();
        if !det.is_finite() || det.abs() <= min_det_eps {
            return Err(VbapError::SingularMatrix { triangle_index });
        }
        let inv_det = 1.0 / det;
        let a = self.cols[0];
        let b = self.cols[1];
        let c = self.cols[2];

        let r0 = b.cross(c).scale(inv_det);
        let r1 = c.cross(a).scale(inv_det);
        let r2 = a.cross(b).scale(inv_det);

        Ok(Self::from_cols(
            Vec3::new(r0.x, r1.x, r2.x),
            Vec3::new(r0.y, r1.y, r2.y),
            Vec3::new(r0.z, r1.z, r2.z),
        ))
    }

    pub fn mul_vec(&self, v: Vec3) -> Vec3 {
        self.cols[0]
            .scale(v.x)
            .add(self.cols[1].scale(v.y))
            .add(self.cols[2].scale(v.z))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius_m: f64,
}

impl SphericalCoord {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, radius_m: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
            radius_m,
        }
    }

    pub fn validate(&self, speaker_id: u32) -> Result<Self, VbapError> {
        if !self.azimuth_deg.is_finite() || self.azimuth_deg < -180.0 || self.azimuth_deg > 360.0 {
            return Err(VbapError::InvalidAngle {
                speaker_id,
                field: "方位角",
                value_deg: self.azimuth_deg.to_string(),
            });
        }
        if !self.elevation_deg.is_finite()
            || self.elevation_deg < -90.0
            || self.elevation_deg > 90.0
        {
            return Err(VbapError::InvalidAngle {
                speaker_id,
                field: "俯仰角",
                value_deg: self.elevation_deg.to_string(),
            });
        }
        if !self.radius_m.is_finite() || self.radius_m <= 0.0 {
            return Err(VbapError::InvalidRadius {
                speaker_id,
                value: self.radius_m.to_string(),
            });
        }
        let mut az = self.azimuth_deg % 360.0;
        if az > 180.0 {
            az -= 360.0;
        }
        if az <= -180.0 {
            az += 360.0;
        }
        Ok(Self {
            azimuth_deg: az,
            elevation_deg: self.elevation_deg,
            radius_m: self.radius_m,
        })
    }

    pub fn to_unit_vec3(&self) -> Vec3 {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        Vec3::new(cos_el * az.sin(), cos_el * az.cos(), el.sin())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerInput {
    pub id: u32,
    pub coord: SphericalCoord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VirtualRole {
    Zenith,
    Nadir,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerNode {
    pub id: u32,
    pub coord: SphericalCoord,
    pub unit_pos: Vec3,
    pub is_virtual: bool,
    pub virtual_role: Option<VirtualRole>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HullConfig {
    pub min_separation_deg: f64,
    pub min_area_eps: f64,
    pub min_det_eps: f64,
    pub negative_gain_eps: f64,
    pub insert_virtual_poles: bool,
    pub zenith_gap_threshold_deg: f64,
    pub nadir_gap_threshold_deg: f64,
    pub virtual_id_base: u32,
    pub drop_virtual_on_output: bool,
}

impl Default for HullConfig {
    fn default() -> Self {
        Self {
            min_separation_deg: 2.0,
            min_area_eps: 1e-6,
            min_det_eps: 1e-5,
            negative_gain_eps: 1e-6,
            insert_virtual_poles: true,
            zenith_gap_threshold_deg: 70.0,
            nadir_gap_threshold_deg: -30.0,
            virtual_id_base: 1_000_000,
            drop_virtual_on_output: true,
        }
    }
}

impl HullConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.min_separation_deg.is_finite()
            || self.min_separation_deg <= 0.0
            || self.min_separation_deg >= 90.0
        {
            return Err(VbapError::InvalidConfig {
                message: "最小扬声器角间距配置需位于 (0.0, 90.0) 度",
            });
        }
        if !self.min_area_eps.is_finite() || self.min_area_eps < 0.0 {
            return Err(VbapError::InvalidConfig {
                message: "最小三角形面积阈值需为非负有限值",
            });
        }
        if !self.min_det_eps.is_finite() || self.min_det_eps <= 0.0 {
            return Err(VbapError::InvalidConfig {
                message: "最小行列式阈值需为正有限值",
            });
        }
        if !self.negative_gain_eps.is_finite() || self.negative_gain_eps < 0.0 {
            return Err(VbapError::InvalidConfig {
                message: "负增益容差阈值需为非负有限值",
            });
        }
        if !self.zenith_gap_threshold_deg.is_finite()
            || self.zenith_gap_threshold_deg < 0.0
            || self.zenith_gap_threshold_deg > 90.0
        {
            return Err(VbapError::InvalidConfig {
                message: "天顶补点阈值需位于 [0.0, 90.0] 度",
            });
        }
        if !self.nadir_gap_threshold_deg.is_finite()
            || self.nadir_gap_threshold_deg < -90.0
            || self.nadir_gap_threshold_deg > 0.0
        {
            return Err(VbapError::InvalidConfig {
                message: "天底补点阈值需位于 [-90.0, 0.0] 度",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VbapTriangle {
    pub index: usize,
    pub vertices: [usize; 3],
    pub speaker_ids: [u32; 3],
    pub normal: Vec3,
    pub area: f64,
    pub determinant: f64,
    pub inverse_matrix: Mat3,
    pub has_virtual_vertex: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpreadConfig {
    pub spread: f64,
    pub max_spread_angle_deg: f64,
    pub ring_count: usize,
    pub samples_per_ring: usize,
    pub center_weight: f64,
    pub energy_blend: bool,
}

impl Default for SpreadConfig {
    fn default() -> Self {
        Self {
            spread: 0.0,
            max_spread_angle_deg: 60.0,
            ring_count: 2,
            samples_per_ring: 8,
            center_weight: 1.0,
            energy_blend: true,
        }
    }
}

impl SpreadConfig {
    pub fn validate(&self) -> Result<(), VbapError> {
        if !self.spread.is_finite() || self.spread < 0.0 || self.spread > 1.0 {
            return Err(VbapError::InvalidSpread {
                value: self.spread.to_string(),
            });
        }
        if !self.max_spread_angle_deg.is_finite()
            || self.max_spread_angle_deg <= 0.0
            || self.max_spread_angle_deg > 120.0
        {
            return Err(VbapError::InvalidConfig {
                message: "最大扩散角度需位于 (0.0, 120.0] 度",
            });
        }
        if self.ring_count == 0 || self.ring_count > 6 {
            return Err(VbapError::InvalidConfig {
                message: "扩散采样环数需位于 [1, 6]",
            });
        }
        if self.samples_per_ring < 4 || self.samples_per_ring > 32 {
            return Err(VbapError::InvalidConfig {
                message: "每环扩散采样点数需位于 [4, 32]",
            });
        }
        if !self.center_weight.is_finite() || self.center_weight <= 0.0 {
            return Err(VbapError::InvalidConfig {
                message: "中心采样权重需为正有限值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GainSolution {
    pub source_dir: Vec3,
    pub primary_triangle_index: usize,
    pub active_triangles: Vec<usize>,
    pub gains: BTreeMap<u32, f64>,
    pub total_energy: f64,
    pub virtual_energy_discarded: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VbapHull {
    pub config: HullConfig,
    pub speakers: Vec<SpeakerNode>,
    pub real_speaker_ids: BTreeSet<u32>,
    pub triangles: Vec<VbapTriangle>,
    pub culled_degenerate_count: usize,
    pub inserted_virtual_roles: BTreeSet<VirtualRole>,
}

impl VbapHull {
    pub fn build(inputs: &[SpeakerInput], config: HullConfig) -> Result<Self, VbapError> {
        config.validate()?;
        if inputs.is_empty() {
            return Err(VbapError::EmptyLayout);
        }
        if inputs.len() < 4 && !config.insert_virtual_poles {
            return Err(VbapError::InsufficientSpeakers {
                count: inputs.len(),
                required: 4,
            });
        }
        if inputs.len() < 3 {
            return Err(VbapError::InsufficientSpeakers {
                count: inputs.len(),
                required: 3,
            });
        }

        let mut seen_ids = BTreeSet::new();
        let mut speakers: Vec<SpeakerNode> = Vec::with_capacity(inputs.len() + 2);
        let mut max_el = -90.0_f64;
        let mut min_el = 90.0_f64;
        let min_sep_rad = config.min_separation_deg.to_radians();

        for item in inputs {
            if !seen_ids.insert(item.id) {
                return Err(VbapError::DuplicateSpeakerId { id: item.id });
            }
            let coord = item.coord.validate(item.id)?;
            let unit_pos = coord.to_unit_vec3().normalize()?;
            for existing in &speakers {
                if unit_pos.angle_rad(existing.unit_pos) < min_sep_rad {
                    return Err(VbapError::CoincidentSpeakers {
                        first_id: existing.id,
                        second_id: item.id,
                    });
                }
            }
            if coord.elevation_deg > max_el {
                max_el = coord.elevation_deg;
            }
            if coord.elevation_deg < min_el {
                min_el = coord.elevation_deg;
            }
            speakers.push(SpeakerNode {
                id: item.id,
                coord,
                unit_pos,
                is_virtual: false,
                virtual_role: None,
            });
        }

        let real_speaker_ids = seen_ids.clone();
        let mut inserted_virtual_roles = BTreeSet::new();
        let mut next_virtual_id = config.virtual_id_base;

        if config.insert_virtual_poles && max_el < config.zenith_gap_threshold_deg {
            while seen_ids.contains(&next_virtual_id) {
                next_virtual_id = next_virtual_id.saturating_add(1);
            }
            seen_ids.insert(next_virtual_id);
            let zenith_coord = SphericalCoord::new(0.0, 90.0, 1.0);
            let zenith_pos = zenith_coord.to_unit_vec3();
            let too_close = speakers
                .iter()
                .any(|s| zenith_pos.angle_rad(s.unit_pos) < min_sep_rad);
            if !too_close {
                speakers.push(SpeakerNode {
                    id: next_virtual_id,
                    coord: zenith_coord,
                    unit_pos: zenith_pos,
                    is_virtual: true,
                    virtual_role: Some(VirtualRole::Zenith),
                });
                inserted_virtual_roles.insert(VirtualRole::Zenith);
                next_virtual_id = next_virtual_id.saturating_add(1);
            }
        }

        if config.insert_virtual_poles && min_el > config.nadir_gap_threshold_deg {
            while seen_ids.contains(&next_virtual_id) {
                next_virtual_id = next_virtual_id.saturating_add(1);
            }
            seen_ids.insert(next_virtual_id);
            let nadir_coord = SphericalCoord::new(0.0, -90.0, 1.0);
            let nadir_pos = nadir_coord.to_unit_vec3();
            let too_close = speakers
                .iter()
                .any(|s| nadir_pos.angle_rad(s.unit_pos) < min_sep_rad);
            if !too_close {
                speakers.push(SpeakerNode {
                    id: next_virtual_id,
                    coord: nadir_coord,
                    unit_pos: nadir_pos,
                    is_virtual: true,
                    virtual_role: Some(VirtualRole::Nadir),
                });
                inserted_virtual_roles.insert(VirtualRole::Nadir);
            }
        }

        if speakers.len() < 4 {
            return Err(VbapError::InsufficientSpeakers {
                count: speakers.len(),
                required: 4,
            });
        }

        let points: Vec<Vec3> = speakers.iter().map(|s| s.unit_pos).collect();
        let raw_faces = build_convex_hull_faces(&points, config.min_det_eps)?;

        let mut canonical_faces = BTreeSet::new();
        for face in raw_faces {
            canonical_faces.insert(canonical_face_tuple(face));
        }

        let mut triangles = Vec::new();
        let mut culled_degenerate_count = 0usize;

        for mut face in canonical_faces {
            let p0 = points[face[0]];
            let p1 = points[face[1]];
            let p2 = points[face[2]];

            let mut e1 = p1.sub(p0);
            let mut e2 = p2.sub(p0);
            let mut cross = e1.cross(e2);
            let cross_norm = cross.norm();
            let area = 0.5 * cross_norm;

            if area <= config.min_area_eps || !area.is_finite() {
                culled_degenerate_count += 1;
                continue;
            }

            let centroid = p0.add(p1).add(p2).scale(1.0 / 3.0);
            if cross.dot(centroid) < 0.0 {
                face.swap(1, 2);
                let q1 = points[face[1]];
                let q2 = points[face[2]];
                e1 = q1.sub(p0);
                e2 = q2.sub(p0);
                cross = e1.cross(e2);
            }

            let normal = cross.scale(1.0 / cross.norm());
            let basis = Mat3::from_cols(points[face[0]], points[face[1]], points[face[2]]);
            let determinant = basis.det();
            if !determinant.is_finite() || determinant.abs() <= config.min_det_eps {
                culled_degenerate_count += 1;
                continue;
            }

            let idx = triangles.len();
            let inverse_matrix = basis.inverse(config.min_det_eps, idx)?;
            let has_virtual_vertex = speakers[face[0]].is_virtual
                || speakers[face[1]].is_virtual
                || speakers[face[2]].is_virtual;

            triangles.push(VbapTriangle {
                index: idx,
                vertices: face,
                speaker_ids: [
                    speakers[face[0]].id,
                    speakers[face[1]].id,
                    speakers[face[2]].id,
                ],
                normal,
                area,
                determinant,
                inverse_matrix,
                has_virtual_vertex,
            });
        }

        if triangles.len() < 4 {
            return Err(VbapError::DegenerateHull {
                triangle_count: triangles.len(),
            });
        }

        Ok(Self {
            config,
            speakers,
            real_speaker_ids,
            triangles,
            culled_degenerate_count,
            inserted_virtual_roles,
        })
    }

    pub fn speaker_id_index_map(&self) -> BTreeMap<u32, usize> {
        let mut map = BTreeMap::new();
        for (idx, speaker) in self.speakers.iter().enumerate() {
            map.insert(speaker.id, idx);
        }
        map
    }

    pub fn solve_spherical(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<GainSolution, VbapError> {
        let coord = SphericalCoord::new(azimuth_deg, elevation_deg, 1.0).validate(0)?;
        self.solve_direction(coord.to_unit_vec3())
    }

    pub fn solve_direction(&self, dir: Vec3) -> Result<GainSolution, VbapError> {
        let source_dir = dir.normalize()?;
        let (tri_idx, raw_gains) = self.select_best_triangle(source_dir)?;

        let mut gains = BTreeMap::new();
        let mut virtual_energy = 0.0_f64;
        let tri = &self.triangles[tri_idx];

        let coeffs = [raw_gains.x, raw_gains.y, raw_gains.z];
        for slot in 0..3 {
            let v_idx = tri.vertices[slot];
            let speaker = &self.speakers[v_idx];
            let g = coeffs[slot].max(0.0);
            if g <= 0.0 {
                continue;
            }
            if self.config.drop_virtual_on_output && speaker.is_virtual {
                virtual_energy += g * g;
            } else {
                *gains.entry(speaker.id).or_insert(0.0) += g;
            }
        }

        let total_energy = normalize_equal_power(&mut gains)?;
        Ok(GainSolution {
            source_dir,
            primary_triangle_index: tri_idx,
            active_triangles: vec![tri_idx],
            gains,
            total_energy,
            virtual_energy_discarded: virtual_energy,
        })
    }

    pub fn solve_with_spread(
        &self,
        dir: Vec3,
        spread_cfg: &SpreadConfig,
    ) -> Result<GainSolution, VbapError> {
        spread_cfg.validate()?;
        let source_dir = dir.normalize()?;
        if spread_cfg.spread <= 1e-9 {
            return self.solve_direction(source_dir);
        }

        let samples = build_spread_samples(source_dir, spread_cfg);
        let (primary_triangle_index, _) = self.select_best_triangle(source_dir)?;

        let mut accum = BTreeMap::new();
        let mut active_set = BTreeSet::new();
        let mut virtual_energy_discarded = 0.0_f64;

        for (sample_dir, weight) in samples {
            if let Ok((tri_idx, raw_gains)) = self.select_best_triangle(sample_dir) {
                active_set.insert(tri_idx);
                let tri = &self.triangles[tri_idx];
                let mut local = BTreeMap::new();
                let coeffs = [raw_gains.x, raw_gains.y, raw_gains.z];
                for slot in 0..3 {
                    let speaker = &self.speakers[tri.vertices[slot]];
                    let g = coeffs[slot].max(0.0);
                    if g <= 0.0 {
                        continue;
                    }
                    if self.config.drop_virtual_on_output && speaker.is_virtual {
                        virtual_energy_discarded += weight * g * g;
                    } else {
                        *local.entry(speaker.id).or_insert(0.0) += g;
                    }
                }
                if normalize_equal_power(&mut local).is_ok() {
                    for (id, g) in local {
                        let entry = accum.entry(id).or_insert(0.0_f64);
                        if spread_cfg.energy_blend {
                            *entry += weight * g * g;
                        } else {
                            *entry += weight * g;
                        }
                    }
                }
            }
        }

        if spread_cfg.energy_blend {
            for val in accum.values_mut() {
                *val = val.max(0.0).sqrt();
            }
        }

        let total_energy = normalize_equal_power(&mut accum)?;
        let active_triangles: Vec<usize> = active_set.into_iter().collect();

        Ok(GainSolution {
            source_dir,
            primary_triangle_index,
            active_triangles,
            gains: accum,
            total_energy,
            virtual_energy_discarded,
        })
    }

    pub fn build_gain_matrix(
        &self,
        source_dirs: &[Vec3],
        spread_cfg: &SpreadConfig,
    ) -> Result<Vec<GainSolution>, VbapError> {
        spread_cfg.validate()?;
        let mut matrix = Vec::with_capacity(source_dirs.len());
        for dir in source_dirs {
            matrix.push(self.solve_with_spread(*dir, spread_cfg)?);
        }
        Ok(matrix)
    }

    fn select_best_triangle(&self, source_dir: Vec3) -> Result<(usize, Vec3), VbapError> {
        let mut best: Option<(bool, f64, usize, Vec3)> = None;
        let eps = self.config.negative_gain_eps;

        for tri in &self.triangles {
            let raw = tri.inverse_matrix.mul_vec(source_dir);
            if !raw.x.is_finite() || !raw.y.is_finite() || !raw.z.is_finite() {
                continue;
            }
            let min_gain = raw.x.min(raw.y).min(raw.z);
            if min_gain < -eps {
                continue;
            }
            let clamped = Vec3::new(raw.x.max(0.0), raw.y.max(0.0), raw.z.max(0.0));
            if clamped.norm_sq() <= 1e-18 {
                continue;
            }
            let prefer_real = !tri.has_virtual_vertex;
            let score = min_gain;
            match best {
                None => best = Some((prefer_real, score, tri.index, clamped)),
                Some((best_real, best_score, best_idx, _)) => {
                    let is_better = (prefer_real && !best_real)
                        || (prefer_real == best_real && score > best_score + 1e-12)
                        || (prefer_real == best_real
                            && (score - best_score).abs() <= 1e-12
                            && tri.index < best_idx);
                    if is_better {
                        best = Some((prefer_real, score, tri.index, clamped));
                    }
                }
            }
        }

        match best {
            Some((_, _, idx, gains)) => Ok((idx, gains)),
            None => Err(VbapError::NoActiveTriangle),
        }
    }
}

fn normalize_equal_power(gains: &mut BTreeMap<u32, f64>) -> Result<f64, VbapError> {
    let energy_sum: f64 = gains.values().map(|g| g * g).sum();
    if !energy_sum.is_finite() || energy_sum <= 1e-18 {
        return Err(VbapError::ZeroEnergyOutput);
    }
    let scale = 1.0 / energy_sum.sqrt();
    let mut normalized_energy = 0.0_f64;
    for val in gains.values_mut() {
        *val *= scale;
        normalized_energy += (*val) * (*val);
    }
    Ok(normalized_energy)
}

fn build_spread_samples(center: Vec3, cfg: &SpreadConfig) -> Vec<(Vec3, f64)> {
    let mut samples = Vec::with_capacity(1 + cfg.ring_count * cfg.samples_per_ring);
    samples.push((center, cfg.center_weight));

    let ref_axis = if center.z.abs() < 0.9 {
        Vec3::new(0.0, 0.0, 1.0)
    } else {
        Vec3::new(1.0, 0.0, 0.0)
    };
    let tangent_u = match ref_axis.cross(center).normalize() {
        Ok(u) => u,
        Err(_) => Vec3::new(1.0, 0.0, 0.0),
    };
    let tangent_v = center.cross(tangent_u);

    let max_angle_rad = (cfg.spread * cfg.max_spread_angle_deg).to_radians();
    for ring in 1..=cfg.ring_count {
        let ratio = ring as f64 / cfg.ring_count as f64;
        let theta = max_angle_rad * ratio;
        let sin_t = theta.sin();
        let cos_t = theta.cos();
        let ring_weight = (1.0 - 0.35 * ratio) / (cfg.samples_per_ring as f64);

        for k in 0..cfg.samples_per_ring {
            let phi = (k as f64 / cfg.samples_per_ring as f64) * std::f64::consts::TAU;
            let offset = tangent_u
                .scale(phi.cos())
                .add(tangent_v.scale(phi.sin()))
                .scale(sin_t);
            let sample = center.scale(cos_t).add(offset);
            if let Ok(unit) = sample.normalize() {
                samples.push((unit, ring_weight));
            }
        }
    }

    samples
}

fn canonical_face_tuple(face: [usize; 3]) -> [usize; 3] {
    if face[0] <= face[1] && face[0] <= face[2] {
        face
    } else if face[1] <= face[0] && face[1] <= face[2] {
        [face[1], face[2], face[0]]
    } else {
        [face[2], face[0], face[1]]
    }
}

fn build_convex_hull_faces(
    points: &[Vec3],
    min_det_eps: f64,
) -> Result<Vec<[usize; 3]>, VbapError> {
    let n = points.len();
    if n < 4 {
        return Err(VbapError::InsufficientSpeakers {
            count: n,
            required: 4,
        });
    }

    let i0 = 0usize;
    let mut i1 = 0usize;
    let mut max_dist_sq = 0.0_f64;
    for (i, p) in points.iter().enumerate().skip(1) {
        let d2 = p.sub(points[i0]).norm_sq();
        if d2 > max_dist_sq {
            max_dist_sq = d2;
            i1 = i;
        }
    }

    let line_dir = points[i1].sub(points[i0]);
    let mut i2 = i0;
    let mut max_area = 0.0_f64;
    for (i, p) in points.iter().enumerate() {
        if i == i0 || i == i1 {
            continue;
        }
        let area = line_dir.cross(p.sub(points[i0])).norm();
        if area > max_area {
            max_area = area;
            i2 = i;
        }
    }

    let base_normal = points[i1].sub(points[i0]).cross(points[i2].sub(points[i0]));
    let mut i3 = i0;
    let mut max_vol = 0.0_f64;
    for (i, p) in points.iter().enumerate() {
        if i == i0 || i == i1 || i == i2 {
            continue;
        }
        let vol = base_normal.dot(p.sub(points[i0])).abs();
        if vol > max_vol {
            max_vol = vol;
            i3 = i;
        }
    }

    if max_vol <= min_det_eps {
        return Err(VbapError::DegenerateHull { triangle_count: 0 });
    }

    let interior = points[i0]
        .add(points[i1])
        .add(points[i2])
        .add(points[i3])
        .scale(0.25);

    let mut faces = vec![
        orient_face(points, [i0, i1, i2], interior),
        orient_face(points, [i0, i2, i3], interior),
        orient_face(points, [i0, i3, i1], interior),
        orient_face(points, [i1, i3, i2], interior),
    ];

    let face_eps = 1e-9_f64;

    for (v, &pv) in points.iter().enumerate() {
        if v == i0 || v == i1 || v == i2 || v == i3 {
            continue;
        }

        let mut visible_indices = Vec::new();
        for (idx, face) in faces.iter().enumerate() {
            let p0 = points[face[0]];
            let normal = points[face[1]].sub(p0).cross(points[face[2]].sub(p0));
            if normal.dot(pv.sub(p0)) > face_eps {
                visible_indices.push(idx);
            }
        }

        if visible_indices.is_empty() {
            continue;
        }

        let visible_set: BTreeSet<usize> = visible_indices.iter().copied().collect();
        let mut directed_edges = BTreeSet::new();
        for &idx in &visible_indices {
            let f = faces[idx];
            directed_edges.insert((f[0], f[1]));
            directed_edges.insert((f[1], f[2]));
            directed_edges.insert((f[2], f[0]));
        }

        let mut horizon = Vec::new();
        for &(a, b) in &directed_edges {
            if !directed_edges.contains(&(b, a)) {
                horizon.push((a, b));
            }
        }

        let mut remaining = Vec::with_capacity(faces.len() - visible_set.len() + horizon.len());
        for (idx, face) in faces.into_iter().enumerate() {
            if !visible_set.contains(&idx) {
                remaining.push(face);
            }
        }

        for (a, b) in horizon {
            remaining.push(orient_face(points, [a, b, v], interior));
        }

        faces = remaining;
    }

    Ok(faces)
}

fn orient_face(points: &[Vec3], mut face: [usize; 3], interior: Vec3) -> [usize; 3] {
    let p0 = points[face[0]];
    let normal = points[face[1]].sub(p0).cross(points[face[2]].sub(p0));
    if normal.dot(p0.sub(interior)) < 0.0 {
        face.swap(1, 2);
    }
    face
}

#[cfg(test)]
mod tests;
